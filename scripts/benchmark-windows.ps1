# Windows PowerShell / PowerShell 7. Uses only synthetic isolated profiles.
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)][string]$BaselineExe,
    [Parameter(Mandatory=$true)][string]$CandidateExe,
    [ValidateRange(1,20)][int]$Runs=5,
    [ValidateRange(5,120)][int]$IdleSeconds=15,
    [string]$OutputCsv="novalab-benchmark.csv"
)
$ErrorActionPreference='Stop'
$baseline=(Resolve-Path -LiteralPath $BaselineExe).Path
$candidate=(Resolve-Path -LiteralPath $CandidateExe).Path
if ($baseline -eq $candidate) { throw 'Choose two different executable files.' }
if (Get-Process -Name novalab -ErrorAction SilentlyContinue) { throw 'Close existing Novalab windows before benchmarking.' }
$root=Join-Path ([System.IO.Path]::GetTempPath()) ("Novalab-benchmark-"+[guid]::NewGuid().ToString("N"))
$null=New-Item -ItemType Directory -Path $root
$rows=[System.Collections.Generic.List[object]]::new()
function Measure-Novalab([string]$label,[string]$exe,[int]$run,[string]$phase,[string]$profile){
    $proc=$null
    try {
        $info=[System.Diagnostics.ProcessStartInfo]::new()
        $info.FileName=$exe
        $info.UseShellExecute=$false
        $info.EnvironmentVariables['LOCALAPPDATA']=$profile
        $info.WorkingDirectory=[System.IO.Path]::GetDirectoryName($exe)
        $clock=[System.Diagnostics.Stopwatch]::StartNew()
        $proc=[System.Diagnostics.Process]::Start($info)
        $ready=$false
        while ($clock.Elapsed.TotalSeconds -lt 60){
            $proc.Refresh()
            if ($proc.HasExited){throw "Application exited early ($label / $phase)."}
            if ($proc.MainWindowHandle -ne [IntPtr]::Zero -and $proc.Responding){$ready=$true;break}
            Start-Sleep -Milliseconds 50
        }
        if (!$ready){throw "No responsive main window within 60 seconds ($label / $phase)."}
        $startup=$clock.Elapsed.TotalMilliseconds
        Start-Sleep -Seconds 3
        $proc.Refresh()
        $cpuStart=$proc.TotalProcessorTime.TotalSeconds
        $sampleClock=[System.Diagnostics.Stopwatch]::StartNew()
        $working=[System.Collections.Generic.List[double]]::new()
        $private=[System.Collections.Generic.List[double]]::new()
        for ($i=0;$i -lt $IdleSeconds;$i++){
            Start-Sleep -Seconds 1
            $proc.Refresh()
            if ($proc.HasExited){throw 'Application exited during idle measurement.'}
            $working.Add($proc.WorkingSet64 / 1MB)
            $private.Add($proc.PrivateMemorySize64 / 1MB)
        }
        $cpu=100*($proc.TotalProcessorTime.TotalSeconds-$cpuStart)/$sampleClock.Elapsed.TotalSeconds/[Environment]::ProcessorCount
        [pscustomobject]@{
            Build=$label; Run=$run; Phase=$phase;
            ExeSHA256=(Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash;
            ExeMiB=[math]::Round((Get-Item -LiteralPath $exe).Length/1MB,2);
            WindowReadyMs=[math]::Round($startup,1);
            WorkingSetMeanMiB=[math]::Round(($working|Measure-Object -Average).Average,2);
            PrivateMeanMiB=[math]::Round(($private|Measure-Object -Average).Average,2);
            IdleCpuMachinePct=[math]::Round($cpu,3);
            LogicalProcessors=[Environment]::ProcessorCount
        }
    } finally {
        if ($null -ne $proc){
            try {
                if (!$proc.HasExited){
                    $null=$proc.CloseMainWindow()
                    if (!$proc.WaitForExit(5000)){ $proc.Kill(); $proc.WaitForExit() }
                }
            } finally { $proc.Dispose() }
        }
    }
}
try {
    for ($run=1;$run -le $Runs;$run++){
        # Alternate order to reduce systematic first/second-run bias.
        $builds=@(@{Label='baseline';Exe=$baseline},@{Label='candidate';Exe=$candidate})
        if ($run % 2 -eq 0){[array]::Reverse($builds)}
        foreach ($b in $builds){
            $profile=Join-Path $root ("{0}-{1}" -f $b.Label,$run)
            $null=New-Item -ItemType Directory -Path $profile
            foreach ($phase in @('fresh-profile','existing-profile')){
                Write-Host "Measuring $($b.Label) / $phase / $run"
                $rows.Add((Measure-Novalab $b.Label $b.Exe $run $phase $profile))
                $rows|Export-Csv -LiteralPath $OutputCsv -NoTypeInformation -Encoding UTF8
            }
        }
    }
    $rows|Group-Object Build,Phase|ForEach-Object{
        $ordered=@($_.Group.WindowReadyMs|Sort-Object)
        $mid=[int][math]::Floor($ordered.Count/2)
        $median=if($ordered.Count%2){$ordered[$mid]}else{($ordered[$mid-1]+$ordered[$mid])/2}
        [pscustomobject]@{Group=$_.Name;Samples=$_.Count;MedianWindowMs=$median;MeanPrivateMiB=[math]::Round(($_.Group.PrivateMeanMiB|Measure-Object -Average).Average,2);MeanCPU=[math]::Round(($_.Group.IdleCpuMachinePct|Measure-Object -Average).Average,3)}
    }|Format-Table -AutoSize
    Write-Host "Raw results: $OutputCsv"
} finally {
    # Only the randomly generated synthetic profile tree is removed.
    Remove-Item -LiteralPath $root -Recurse -Force
}
