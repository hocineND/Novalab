# Run in a disposable Windows x64 VM after cargo build --release --workspace.
# Does not register COM classes or alter Explorer. Uses a synthetic scan only.
param([string]$Bin = (Join-Path $PSScriptRoot '..\..\target\release'))
$ErrorActionPreference = 'Stop'
$dll = (Resolve-Path (Join-Path $Bin 'novaviewer_shell.dll')).Path
$exe = Join-Path (Split-Path $dll) 'novalab.exe'
if (!(Test-Path $exe)) { throw "Missing worker: $exe" }
if (![Environment]::Is64BitProcess) { throw 'Use 64-bit PowerShell' }
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
public static class NovaShellSmoke {
    [DllImport("kernel32", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern IntPtr LoadLibraryW(string path);
    [DllImport("kernel32", CharSet=CharSet.Ansi, ExactSpelling=true)]
    static extern IntPtr GetProcAddress(IntPtr module, string name);
    [DllImport("shlwapi.dll")]
    static extern IntPtr SHCreateMemStream(byte[] data, uint length);
    [DllImport("gdi32.dll")]
    static extern bool DeleteObject(IntPtr bitmap);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)]
    delegate int GetFactory(ref Guid clsid, ref Guid iid, out IntPtr factory);
    [ComImport, Guid("00000001-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IFactory {
        [PreserveSig] int CreateInstance(IntPtr outer, ref Guid iid, out IntPtr obj);
        [PreserveSig] int LockServer(int locked);
    }
    [ComImport, Guid("B824B49D-22AC-4161-AC8A-9916E8FA3F7F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IInit {
        [PreserveSig] int Initialize([MarshalAs(UnmanagedType.Interface)] IStream stream, uint mode);
    }
    [ComImport, Guid("E357FCCD-A995-4576-B01F-234630154E96"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IThumb {
        [PreserveSig] int GetThumbnail(uint size, out IntPtr bmp, out uint alpha);
    }
    static void Check(int hr) { if(hr < 0) Marshal.ThrowExceptionForHR(hr); }
    static object Instance(GetFactory get, string classId, Guid iid) {
        Guid clsid=new Guid(classId), factoryId=typeof(IFactory).GUID;
        IntPtr raw=IntPtr.Zero, obj=IntPtr.Zero;
        object factory=null;
        try {
            Check(get(ref clsid,ref factoryId,out raw));
            factory=Marshal.GetObjectForIUnknown(raw);
            Check(((IFactory)factory).CreateInstance(IntPtr.Zero,ref iid,out obj));
            return Marshal.GetObjectForIUnknown(obj);
        } finally {
            if(obj!=IntPtr.Zero) Marshal.Release(obj);
            if(factory!=null) Marshal.ReleaseComObject(factory);
            if(raw!=IntPtr.Zero) Marshal.Release(raw);
        }
    }
    public static void Run(string path) {
        IntPtr module=LoadLibraryW(path);
        if(module==IntPtr.Zero) throw new System.ComponentModel.Win32Exception();
        IntPtr address=GetProcAddress(module,"DllGetClassObject");
        if(address==IntPtr.Zero) throw new Exception("Missing COM export");
        var get=(GetFactory)Marshal.GetDelegateForFunctionPointer(address,typeof(GetFactory));
        object handler=null, streamObject=null;
        IntPtr stream=IntPtr.Zero, bmp=IntPtr.Zero;
        try {
            handler=Instance(get,"A6C0B7F9-8611-48F6-B7A1-6F5F8C617C42",typeof(IThumb).GUID);
            byte[] fixture=System.Text.Encoding.ASCII.GetBytes("v 0 0 0\nv 1 0 0\nv 0 1 0\nv 0 0 1\nf 1 2 3\nf 1 3 4\nf 1 4 2\nf 2 4 3\n");
            stream=SHCreateMemStream(fixture,(uint)fixture.Length);
            if(stream==IntPtr.Zero) throw new Exception("Stream creation failed");
            streamObject=Marshal.GetObjectForIUnknown(stream);
            Check(((IInit)handler).Initialize((IStream)streamObject,0));
            uint alpha;
            Check(((IThumb)handler).GetThumbnail(128,out bmp,out alpha));
            if(bmp==IntPtr.Zero || alpha!=2) throw new Exception("Invalid thumbnail result");
            Console.WriteLine("Thumbnail COM smoke: passed (128 px, ARGB)");
        } finally {
            if(bmp!=IntPtr.Zero) DeleteObject(bmp);
            if(handler!=null) Marshal.ReleaseComObject(handler);
            if(streamObject!=null) Marshal.ReleaseComObject(streamObject);
            if(stream!=IntPtr.Zero) Marshal.Release(stream);
        }
        // Verify the second CLSID is constructible, without creating an Explorer window.
        object preview=Instance(get,"9C41957E-6D28-4D31-9D86-8209D94129E1",new Guid("8895B1C6-B41F-4C1C-A562-0D564250836F"));
        Marshal.ReleaseComObject(preview);
        Console.WriteLine("Preview COM factory smoke: passed");
        // DLL deliberately remains loaded until this disposable host exits.
    }
}
'@
[NovaShellSmoke]::Run($dll)
