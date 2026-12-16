// VISIBILITY: LZRPRF-OPEN-SOURCE
//! What the operating system allows inside a container on macOS, as sandbox-exec takes it.
//! The reasons for every text stand above it. What the window's container does not refuse is said plainly there.

/// The computer's own list of certificate authorities.
pub const ROOTS: &str = if cfg!(target_os = "macos") { "/private/etc/ssl/cert.pem" } else { "/etc/ssl/certs/ca-certificates.crt" };

/// The page container: every line is an allowance, and what is not listed is refused: all network use, writing any file,
/// reading any file outside the system's folders and the program's own, starting another program or a second process,
/// signalling another process, asking another program to open something, and every system service. So the program in it
/// has no window, no keyboard, no clipboard and no view of other programs, and cannot learn the computer's name, its other
/// processes or its network.
///
/// Code: the program may load itself and the system's libraries, and no other file, not even one in its own folder. That
/// needs a refusal of its own (`file-map-executable`), because macOS lets a contained program load as code any file it may
/// read. One thing macOS does not refuse on its own: creating "System V" shared memory, semaphores and message queues. The
/// whole computer has only a few, so the three calls that create them are refused by number, and a contained program
/// cannot use them up for everyone else. The settings it may read (`sysctl-read`) are the system's kind, version and
/// hardware, which the system's own libraries ask for as they load; none names the computer, its user or its network.
///
/// Its limits (contain.rs): 30 seconds of processor time, no byte written into a file, no memory dump, at most 256 open
/// files, no more memory than a shell holds plus 2 GiB, each set as the limit that counts now and as the one that may not
/// be raised again; a limit the system will not set starts nothing. It is told the variables named and no other.
///
/// The text ends inside its last list, which `contain_macos` closes after the folders above the program.
pub const CONTAINER: &str = r#"(version 1)
(deny default)
(deny syscall-unix (syscall-number SYS_shmget SYS_semget SYS_msgget))
(allow process-exec (literal (param "APP")))
(deny file-map-executable)
(allow file-map-executable (subpath "/System") (subpath "/usr/lib") (literal (param "APP")))
(allow sysctl-read
  (sysctl-name-prefix "hw.") (sysctl-name-prefix "machdep.cpu.") (sysctl-name-prefix "kern.osvariant")
  (sysctl-name "kern.ostype") (sysctl-name "kern.osrelease") (sysctl-name "kern.osversion")
  (sysctl-name "kern.osproductversion") (sysctl-name "kern.osproductversioncompat") (sysctl-name "kern.version")
  (sysctl-name "kern.maxfilesperproc") (sysctl-name "kern.argmax") (sysctl-name "kern.ngroups")
  (sysctl-name "kern.usrstack64") (sysctl-name "kern.secure_kernel") (sysctl-name "kern.willshutdown")
  (sysctl-name "kern.hv_vmm_present") (sysctl-name "vm.footprint_suspend")
  (sysctl-name "sysctl.proc_native") (sysctl-name "sysctl.proc_cputype") (sysctl-name "sysctl.proc_translated"))
(allow file-read*
  (subpath "/System") (subpath "/usr/lib") (subpath "/usr/share") (subpath "/private/etc/ssl")
  (literal "/") (literal "/dev/null") (literal "/dev/random") (literal "/dev/urandom")
  (subpath (param "OWN")))
(deny file-read* (subpath "/System/Volumes"))
(allow file-read* (subpath "/System/Volumes/Preboot/Cryptexes"))
(allow file-read-metadata
  (literal "/") (literal "/usr") (literal "/Library") (literal "/dev") (literal "/private")
  (literal "/private/etc") (literal "/private/var") (literal "/private/var/db") (literal "/etc") (literal "/var")
  (literal "/System/Volumes") (literal "/System/Volumes/Preboot")
"#;

/// What the fetch container is allowed on top of it: one socket file, behind which lzrprf holds the
/// connection to the site, and the list of certificate authorities. It has no network of its own. So whatever a site sends
/// it, the program in it can reach no other place, read no file of yours, write nothing and start nothing. Its limits are
/// the page container's, and it is told no variable at all.
pub const FETCH: &str = r#"(allow network-outbound (literal (param "WAY")))
(allow file-read* (literal (param "ROOTS")))
(allow file-read* (literal (param "HEADERS")))
"#;

/// The profiles' role, on top of the page container's: the folder of the profiles, which it neither removes nor renames, and no
/// network (profile.rs).
pub const PROFILES_ROLE: &str = r#"(allow file-read* file-write* (subpath (param "PROFILES")))
(deny file-write-unlink (literal (param "PROFILES")))
(allow file-read-metadata (literal (param "ROOT")))
"#;

/// The brain's, on top of the page container's. Its own profile's folder, whole, with the socket files in it (the folder
/// itself it neither removes nor renames, so no link takes its place); no other
/// profile's, and of the first profile's folder, which is also lzrprf's own, not the program, its tests, their proof or the
/// lists it is held to. What it reads beside the program it reads by name: the list of addresses never opened, which parts
/// are on, the filters and the signed manifest they are held to. The browser's file and its release file are looked at, to
/// see that they are still the ones this window began with. No network, no process, no service of the system.
pub const BRAIN: &str = r#"(allow file-read* file-write* (subpath (param "DIR")))
(deny file-write-unlink (literal (param "DIR")))
(allow network-bind network-inbound (local unix-socket (subpath (param "DIR"))))
(deny file-read* file-write* (subpath (string-append (param "DIR") "/profiles")))
(deny file-read* file-write* (subpath (string-append (param "DIR") "/lzrprf-gnt")))
(deny file-read* file-write* (subpath (string-append (param "DIR") "/lzrprf-jobs")))
(deny file-write* (require-all (subpath (param "DIR")) (regex #"/(lzrprf|lzrprf-native|lzrbrwsr-layer|selftest|selftest\.lock|selftest\.txt|layer\.log|proven|untested|blocklist|permit-rules|release\.manifest[a-z.]*|ubo-[-a-z0-9.]+\.txt|filters-local\.txt)$")))
(deny file-read* file-write* (require-all (subpath (param "DIR")) (regex #"/(\.new\.[A-Za-z0-9]+|install\.[0-9]+|verify\.[0-9]+)(/|$)")))
(allow file-write* (literal "/dev/null"))
(allow file-read* (require-all (subpath (param "BESIDE")) (regex #"/(blocklist|parts|permit-rules|release\.manifest|release\.manifest\.sig|release\.manifest\.approval|ubo-[-a-z0-9.]+\.txt|filters-local\.txt)$")))
(allow file-read* (subpath (param "BROWSER")) (literal (param "RELEASE")))
"#;

/// What every brain may read in the state folder beside the names it may write (names.rs): the lists the installation carries, the record of the parts and
/// the proof. The signed lists are checked by their signatures after they are read.
pub const SHARED_READ: &str = r#"(blocklist|parts|permit-rules|proven|untested|release\.manifest|release\.manifest\.sig|release\.manifest\.approval|ubo-[-a-z0-9.]+\.txt|filters-local\.txt)"#;
/// What the system's picture decoder (sips) may do on top of the page container: the one file it reads (IN), the one file it
/// writes (OUT, which it may also look at), and a folder of its own for the file sips writes first (TMP, its TMPDIR). Two
/// things of the system are all its decoder of AVIF and HEIC needs, measured on macOS build 26B123: one system service by
/// name, the video decoder, which decodes in a process of the system's own, and one kind of connection to the graphics
/// driver, IOSurfaceRoot's, to read the picture that service hands back in graphics memory. Without either, sips writes
/// nothing (tried 2026-11-21: without the second, sips itself fails to write). The bytes both read are the site's: the
/// site chooses every one. The folders above the picture's folder may be known to exist, and no more.
///
/// The program started in it is lzrprf's gate, which waits for one byte and then becomes sips, the one other program the
/// container lets start: so sips starts only after the system said the process is contained. At every start the system is
/// asked whether this container lets another service be named, and the tries show it writes no second name for a file of
/// yours (started.rs). Its limits are the page container's, but for the PNG it writes: 16 MiB. It sees one variable, its
/// TMPDIR.
pub const DECODER: &str = r#"(allow file-read* (literal (param "IN")))
(allow file-write* (literal (param "OUT")))
(allow file-read-metadata (literal (param "OUT")))
(allow file-read* file-write* (subpath (param "TMP")))
(allow mach-lookup (global-name "com.apple.coremedia.videodecoder"))
(allow iokit-open-user-client (iokit-user-client-class "IOSurfaceRootUserClient"))
(allow process-exec (literal "/usr/bin/sips"))
"#;

/// What the system's video converter (avconvert) may do on top of the page container: the one file it reads (IN, the stream
/// joined from its parts), the one file it writes (OUT, the MP4), a folder of its own for the copy avconvert writes first
/// (TMP, its TMPDIR), and two services of the system by name, which is all it needs to rewrap a stream with sound without
/// decoding it, measured on macOS build 26B123 (2026-11-21): the register of sound decoders, without which it cannot read
/// the stream's sound ("unable to read"), and the read-only map of the system's file types, without which it knows no kind
/// of file to write ("file extension mp4 not valid"). Without TMP it fails too. No network, no other file of yours, no
/// other program; it is started behind the same gate as sips. These two names are reachable from this process alone,
/// never from the window's, which then plays an MP4 as it plays any. A flaw in avconvert that a site's stream reaches is
/// held by this container and its limits: the decoder's, but for the files it writes, 96 MiB each.
pub const CONVERTER: &str = r#"(allow file-read* (literal (param "IN")))
(allow file-write* (literal (param "OUT")))
(allow file-read-metadata (literal (param "OUT")))
(allow file-read* file-write* (subpath (param "TMP")))
(allow mach-lookup (global-name "com.apple.audio.AudioComponentRegistrar") (global-name "com.apple.lsd.mapdb"))
(allow process-exec (literal "/usr/bin/avconvert"))
"#;

/// What the window may do. A window needs the system's services, so this text is written the other way round: what a
/// program of yours may do, without the things below. No network of any kind. No writing of any file. No starting of any
/// program but the one it is, in this same container (and osascript, the window's script host). No asking the system to
/// open an address, a file or another program for it. No command to another program. No writing of your settings. No
/// signal to any other process. No reading under /Users or on another disk, apart from your settings, your fonts, keyboard
/// layouts and input methods; of the folders the application names (names.rs "looked", added by begin.rs `looked`) and the
/// folders above them, it may know that they are there and no more, so that an Open panel can open at them. What it reads
/// on descriptor 0 and writes on descriptor 1 is its talk with lzrprf.
///
/// The system services it may look up by name are listed one by one: those a window's process was seen to ask for on macOS
/// build 26B123 (drawing, fonts, typing, the clipboard, the Dock and the menu bar, settings, the log, sound, privacy
/// prompts, launch services, Apple events, notifications), the system's video decoder, which lets the system's player in it
/// show a picture of a video you clicked, and one local name, the clipboard's, because you paste into the address bar. Two
/// were tried and shown to be needed: the video decoder (without it the player says "Cannot Decode") and the graphics
/// card's shader compiler (the system draws on the graphics card and teaches it a new step for each new way of drawing,
/// and without the compiler it ends the window's process at that moment). Every other lookup by name is refused, the
/// helper of the Services menu among them. MenuBarAgent displays the application menus on macOS 27.
/// The separate Services helper stays unavailable because it lets another program act on what the
/// window hands it.
///
/// What this container does NOT refuse, said plainly: what a program of yours may do besides the things above, shared
/// memory, devices and their drivers among it; and what a listed service hands back is not a lookup. So this container is
/// weaker than the page container, and the window's text is the browser's own, never a site's.
pub const WINDOW_CONTAINER: &str = r#"(version 1)
(allow default)
(deny network*)
(deny file-write*)
(allow file-write* (literal "/dev/null"))
(deny process-fork)
(deny process-exec)
(allow process-exec (literal "/usr/bin/osascript"))
(deny lsopen)
(deny appleevent-send)
(deny user-preference-write)
(deny signal)
(allow signal (target self))
(deny mach-lookup)
(allow mach-lookup
  (global-name "com.apple.windowserver.active")
  (global-name "com.apple.CARenderServer")
  (global-name "com.apple.CoreDisplay.master")
  (global-name "com.apple.CoreDisplay.Notification")
  (global-name "com.apple.cvmsServ")
  (global-name "com.apple.MTLCompilerService")
  (global-name "com.apple.window_proxies")
  (global-name "com.apple.dock.server")
  (global-name "com.apple.dock.fullscreen")
  (global-name "com.apple.MenuBarAgent.systemservices")
  (global-name "com.apple.windowmanager.server")
  (global-name "com.apple.iohideventsystem")
  (global-name "com.apple.coreservices.launchservicesd")
  (global-name "com.apple.lsd.mapdb")
  (global-name "com.apple.CoreServices.coreservicesd")
  (global-name "com.apple.coreservices.appleevents")
  (global-name "com.apple.runningboard")
  (global-name "com.apple.distributed_notifications@Uv3")
  (global-name "com.apple.distributed_notifications@1v3")
  (global-name "com.apple.system.notification_center")
  (global-name "com.apple.cfprefsd.daemon")
  (global-name "com.apple.cfprefsd.agent")
  (global-name "com.apple.logd")
  (global-name "com.apple.diagnosticd")
  (global-name "com.apple.system.logger")
  (global-name "com.apple.fonts")
  (global-name "com.apple.FontObjectsServer")
  (global-name "com.apple.FontRegistry.FontRegistryUIAgent")
  (global-name "com.apple.colorsyncd")
  (global-name "com.apple.colorsync.useragent")
  (global-name "com.apple.tsm.uiserver")
  (global-name "com.apple.inputmethodkit.getxpcendpoint")
  (global-name "com.apple.inputmethodkit.launchagent")
  (global-name "com.apple.inputmethodkit.launcher")
  (global-name "com.apple.inputmethodkit.setxpcendpoint")
  (global-name "com.apple.pasteboard.1")
  (global-name "com.apple.iconservices")
  (global-name "com.apple.iconservices.store")
  (global-name "com.apple.audio.audiohald")
  (global-name "com.apple.audio.SystemSoundServer-OSX")
  (global-name "com.apple.coremedia.videodecoder")
  (global-name "com.apple.tccd")
  (global-name "com.apple.VoiceOver.running") (local-name "com.apple.CFPasteboardClient"))
(deny file-read* (subpath "/Users") (subpath "/Volumes") (subpath (param "HOME")) (subpath "/System/Volumes/Data/Users") (subpath "/System/Volumes/Data/Volumes") (subpath (string-append "/System/Volumes/Data" (param "HOME"))))
(allow file-read*
  (subpath (string-append (param "HOME") "/Library/Preferences")) (subpath (string-append (param "HOME") "/Library/Fonts"))
  (subpath (string-append (param "HOME") "/Library/Keyboard Layouts")) (subpath (string-append (param "HOME") "/Library/Input Methods"))
  (subpath (string-append "/System/Volumes/Data" (param "HOME") "/Library/Preferences")) (subpath (string-append "/System/Volumes/Data" (param "HOME") "/Library/Fonts"))
  (subpath (string-append "/System/Volumes/Data" (param "HOME") "/Library/Keyboard Layouts")) (subpath (string-append "/System/Volumes/Data" (param "HOME") "/Library/Input Methods")))
(allow file-read-metadata (literal "/Users") (literal "/Volumes") (literal (param "HOME")) (literal (string-append (param "HOME") "/Library")))
"#;

/// The terminal's container: the browser's drawing program runs in it, started by lzrprf on a layered run, and the
/// browser's chat roles are built on it. No file but its program and the system's own, no network, no second process,
/// no shared memory, and no code mapped but the program's own.
pub const TRMNL_CONTAINER: &str = "(version 1)
(deny default)
(deny syscall-unix (syscall-number SYS_shmget SYS_semget SYS_msgget))
(allow process-exec (literal (param \"APP\")))
(deny file-map-executable)
(allow file-read* (subpath \"/System/Volumes/Preboot/Cryptexes\") (literal \"/\") (literal (param \"APP\")))
(allow sysctl-read (sysctl-name \"hw.pagesize_compat\"))
";

/// The address space, in KiB, a terminal's or a chat's role may take on top of what its shell holds. At 64 MiB about one
/// start in 250 died at once of signal 5 (macOS gives some programs a guarded allocator that does not fit in it). Measured
/// on 2026-12-02 with /bin/cat: plus 64 MiB 5 of 4000 starts died, plus 320 MiB 0 of 4000.
pub const TRMNL_ROOM: i64 = 327680;

/// The terminal container's limits, set by the shell it is started under: no byte written to a file, no memory dump, at
/// most 16 open files, no more memory than its shell holds plus TRMNL_ROOM, and of the variables the seal alone.
pub fn trmnl_limits() -> String {
    r#"limit() { ulimit -S "$@" && ulimit -H "$@"; } && v=$(/bin/ps -o vsz= -p $$) && limit -f 0 && limit -c 0 && { limit -n 16 2>/dev/null || [ "$(ulimit -H -n)" -le 16 ] 2>/dev/null; } && limit -v $((v + ROOM)) && exec /usr/bin/env -i "LZRPRF_SEAL=$LZRPRF_SEAL" "$@""#.replace("ROOM", &TRMNL_ROOM.to_string())
}

/// LZRGNT's model (role "model", model.rs): the runtime's server, serving one model file. No network out, no file of yours
/// but the one model, one folder of its own to write, and one listener on this machine's loopback, at the port lzrprf
/// chose, added after it with the folders above APP, MODEL and RUN. Started with -D APP, OWN (the server), SNAP (lzrprf's
/// copy of the runtime), LIB (its library), MODEL (the model's link) and RUN (its run folder).
pub const MODEL_CONTAINER: &str = r#"(version 1)
(deny default)
(deny syscall-unix (syscall-number SYS_shmget SYS_semget SYS_msgget))
(allow process-exec (literal (param "APP")))
(deny file-map-executable)
(allow file-map-executable (subpath "/System") (subpath "/usr/lib") (literal (param "APP")) (literal (param "LIB")))
(allow sysctl-read
  (sysctl-name-prefix "hw.") (sysctl-name-prefix "machdep.cpu.") (sysctl-name-prefix "kern.osvariant")
  (sysctl-name "kern.ostype") (sysctl-name "kern.osrelease") (sysctl-name "kern.osversion")
  (sysctl-name "kern.osproductversion") (sysctl-name "kern.osproductversioncompat") (sysctl-name "kern.version")
  (sysctl-name "kern.maxfilesperproc") (sysctl-name "kern.argmax") (sysctl-name "kern.ngroups")
  (sysctl-name "kern.usrstack64") (sysctl-name "kern.secure_kernel") (sysctl-name "kern.willshutdown")
  (sysctl-name "kern.hv_vmm_present") (sysctl-name "vm.footprint_suspend")
  (sysctl-name "sysctl.proc_native") (sysctl-name "sysctl.proc_cputype") (sysctl-name "sysctl.proc_translated"))
(allow file-read*
  (subpath "/System") (subpath "/usr/lib") (subpath "/usr/share")
  (literal "/") (literal "/dev/null") (literal "/dev/random") (literal "/dev/urandom")
  (subpath (param "SNAP")) (literal (param "MODEL")))
(deny file-read* (subpath "/System/Volumes"))
(allow file-read* (subpath "/System/Volumes/Preboot/Cryptexes"))
(allow file-read* file-write* (subpath (param "RUN")))
(deny file-write-unlink (literal (param "RUN")))
(allow file-read-metadata
  (literal "/") (literal "/usr") (literal "/Library") (literal "/dev") (literal "/private")
  (literal "/private/etc") (literal "/private/var") (literal "/private/var/db") (literal "/etc") (literal "/var")
  (literal "/System/Volumes") (literal "/System/Volumes/Preboot"))
"#;
