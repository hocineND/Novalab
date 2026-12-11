# NovaViewer Explorer thumbnail bridge — candidate

Small native Rust COM DLL. Windows thumbnail provider CLSID {A6C0B7F9-8611-48F6-B7A1-6F5F8C617C42}. Implements IClassFactory, IInitializeWithStream and IThumbnailProvider, using the existing viewer executable only as a bounded stream worker. No mesh parsing, GPU, external paths, network or dossier access in the DLL. Uses the same windows-rs 0.58 version as the app. No third-party shell extension source copied.

- Limit: 32 MiB stream, two concurrent workers per host, 32–512 px, fixed-size BGRA response, five-second cooperative read/child deadline, no permanent temp files. A blocking external IStream::Read or OS process operation cannot be forcibly timed out by this code; isolation and real acceptance are mandatory.
- Registration deliberately absent. Do not register in Explorer until Windows compile/tests and disposable-surrogate smoke tests pass. Use Windows default thumbnail isolation and IInitializeWithStream; never set DisableProcessIsolation. Respect existing handlers, use explicit opt-in and own registration cleanup. DLL should reside next to novalab.exe in trusted installation directory.
- Preview pane and interactive preview not implemented. Separate PreviewHandler class/host required.
- References: https://learn.microsoft.com/en-us/windows/win32/api/thumbcache/nn-thumbcache-ithumbnailprovider ; https://learn.microsoft.com/en-us/windows/win32/shell/thumbnail-providers ; https://learn.microsoft.com/en-us/windows/win32/shell/preview-handlers
