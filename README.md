<!-- VISIBILITY: LZRPRF-PUBLIC -->
# lzrprf

lzrprf lets you use the LZRBRWSR browser with zero trust. That includes the features built into the browser, such
as the LZRGNT agent.

LZRBRWSR is closed source. Zero trust means that you do not have to believe it behaves well. The browser runs in a
sandbox, where it has no network, cannot open your files and cannot start programs. Whenever it needs something
from outside, it has to ask lzrprf. lzrprf is small and its source is public for review (not open source: see LICENSE), so you can read exactly what it allows.

    websites  <-->  lzrprf  <-->  the browser, in a sandbox
                      |
                   your Mac

lzrprf is about 4,300 lines of Rust, not counting comments and tests. It has no dependencies.

## Status

The released LZRBRWSR is protected by lzrprf, but not yet by this standalone program on its own.

In the released app, one closed program does both jobs: the browser's own work and the work described here.
It is built from many of the files in `src/`. It already runs the page renderer, the HTTPS client and the window in
sandboxes, but the program itself runs outside one. This repository is the standalone layer the browser is moving
into, step by step. The code here covers web pages, the terminal and LZRGNT's model so far. The browser's other
features follow. This page will name the first release that starts through this program alone.

## What lzrprf does

- It starts the browser in a sandbox, and first tests that the sandbox works on your Mac.
- It opens every network connection for the browser, and only to the public internet.
- It starts the few helper programs the browser needs, each in its own sandbox.
- It starts your shells and keeps their terminals, so the browser can read a shell but never type into it.
- It draws your terminal in a window of its own and sends your keys to the shell you chose, and to no other.
- It asks you before anything a sandbox cannot limit, such as an update.
- It installs an update only if the update is signed and you said yes.

## How a page loads

1. You type an address. The window passes it through lzrprf to the browser.
2. The browser asks lzrprf to look up the host name. lzrprf does the lookup itself.
3. The browser asks lzrprf for a connection. lzrprf checks that the address is on the public internet, connects,
   and keeps the socket.
4. The browser sends its HTTPS request through lzrprf. lzrprf copies the encrypted bytes in both directions and
   counts them.
5. The browser renders the page in a second sandboxed process and draws it in the window.

The browser never holds a connection to a website and never starts a program itself. If the browser has a bug, or
worse, the sandbox and lzrprf stand between it and your Mac.

## The rules

lzrprf enforces these rules. The reference below names the file for each.

- **The browser starts only in a sandbox that was tested first.** lzrprf tries the actions the sandbox must block.
  If one of them works, no window opens.
- **The browser never holds a connection to a website.** lzrprf opens each connection and keeps the socket.
- **lzrprf connects only to the public internet.** It refuses addresses of your Mac and of your own network.
- **A Tor window uses Tor for every connection.**
- **Every connection has a byte limit.** The browser cannot raise the limit above lzrprf's maximum.
- **lzrprf decides which helper programs exist.** There are eight. The browser cannot supply a program path or a
  sandbox rule.
- **lzrprf asks you, in its own dialog.** A button drawn by the browser does not count as your yes.
- **An update needs two valid signatures and your yes.** An older release is never installed.
- **An address never leaves a private or Tor window for another kind of window.**
- **A malformed message from the browser ends the session.** lzrprf does not try to repair it.
- **When you close the window, lzrprf stops everything it started.**

## What lzrprf cannot do

lzrprf limits what the browser can do to your Mac. It does not make the web safe.

- **lzrprf does not read what the browser sends to a website.** The traffic is encrypted, and the browser chooses
  the host and the request. A dishonest browser could send information out that way. lzrprf controls where
  connections go and how many bytes they carry.
- **The browser can write to an open connection without asking again.** It holds one end of a local socket pair
  for each connection. Those bytes still count toward the limit.
- **The window's sandbox is weaker than the browser's.** A window needs macOS services for drawing, fonts and
  typing. Its sandbox starts from what any program may do and takes away the network, writing files, starting
  programs, controlling other programs and reading your files. Everything else an ordinary program may do stays
  allowed. The window runs the app's own code, never a website's.
- **`launchctl`, `ps`, `plutil` and `codesign` run outside a sandbox.** They change or read your own launchd jobs and
  processes, so they run as you. The browser picks
  only the verb and the job; switching one off needs your yes in lzrprf's dialog.
- **The installer runs outside a sandbox.** It has to replace the app's files. It is a short shell script that
  you can read. lzrprf starts it only after the signatures are checked and you said yes.
- **The browser reads everything your shells print.** It needs the text to draw it, and it has the network
  through lzrprf. It can read what a shell prints; it can never type into a shell.
- **A website still sees your internet address,** unless you use a Tor window.

## Build and test

    cargo build --release
    cargo test

lzrprf builds with a standard Rust toolchain on macOS. To open a window it has to be inside the LZRBRWSR app,
because it reads a file that is signed with the app.

## Found a problem?

See [SECURITY.md](SECURITY.md).

---

# Reference

The rest of this page describes the messages between the browser and lzrprf, for readers of the code.

The source code uses two words of its own: `brain` means the browser's sandboxed program, and `layer` means lzrprf.

## The frame

lzrprf and the browser talk over one pair of UNIX stream sockets. Code: `src/frame.rs`.

    length u32 (of what follows) | kind u8 | number u32 | fields, each: length u16, bytes     (little-endian)

- A frame is at most 16,384 bytes and has at most 64 fields.
- A frame can carry up to 3 file descriptors (SCM_RIGHTS).
- `number` is chosen by the sender of a request and comes back in the response.
- Responses can arrive in any order.
- Every field has its own size limit.
- A frame that breaks one of these rules ends the session.

## The messages

From the browser:

| Kind | What it asks for | Response |
|---|---|---|
| 1 START | start a helper program | STARTED or REFUSED |
| 2 END | end, kill, pause or continue a helper | ENDED, when the process is gone |
| 3 CONNECT | open a connection to a host | CONNECTED or REFUSED |
| 4 FIND | look up a host name | FOUND or REFUSED |
| 11 PLACE | install an update | STARTED, then ENDED; or REFUSED |
| 12 WINDOW | open another window | ANSWER |
| 13 AGAIN | restart the browser | none |
| 16 HOLDS | check an update's signature | ANSWER |
| 17 PROFILE | create, rename or remove a profile | ANSWER |
| 20 ALLOW | set new byte limits for a connection | ANSWER |
| 21 CARRIED | read a connection's byte counts | ANSWER |
| 22 CLOSED | close a connection | none |
| 23 MODEL | carry one question to LZRGNT's model | ANSWER or REFUSED |

From lzrprf:

| Kind | What it says |
|---|---|
| 64 HELLO | the protocol version, and how lzrprf was started (`run`, `incognito`, `tor` or `try`) |
| 65 STARTED | a helper started; its handle and process ID |
| 66 ENDED | a helper ended; its exit status or signal |
| 67 CONNECTED | the address that was reached |
| 68 FOUND | the addresses of a host, each marked public or local |
| 69 ANSWER | the response to the request with that number |
| 71 REFUSED | one reason from the list below, never free text |
| 72 READY | LZRGNT's model is ready; its handle, and the port that names it |

Reasons for REFUSED:

| | Reason | | Reason |
|---|---|---|---|
| 1 | no such helper | 7 | no route to the host |
| 2 | a value has the wrong form | 8 | the address is your Mac or your own network |
| 3 | too many at once | 9 | could not connect |
| 4 | could not start | 10 | not allowed in a Tor window |
| 5 | not sandboxed | 11 | this release may not be installed here |
| 6 | no such host | 12 | you said no |

## The roles (START)

A role is the name of a helper program the browser can ask for. Code: `src/roles.rs`.

| Role | Program | At once |
|---|---|---|
| page | the browser's page renderer | 128 |
| fetcher | the browser's HTTPS client | 8 |
| picture | macOS's `sips`, to decode one picture | 8 |
| video | macOS's `avconvert`, to convert one video | 8 |
| sound | macOS's `osascript`, with the app's own sound script | 8 |
| shell | your own login shell, on a terminal lzrprf opens and keeps | 8 |
| model | LZRGNT's model runtime, serving one model file | 8 |
| launchd | macOS's `launchctl`, for one of your launchd jobs | 8 |
| look | macOS's `ps`, `plutil` or `codesign`, to read about your Mac for the browser | 8 |

- The program and the sandbox for each role are fixed in `src/roles.rs` and `src/profiles.rs`.
- After each start, lzrprf asks macOS whether the new process is sandboxed. If not, it stops the process. A shell is
  the exception: it is yours and runs as you, as in Terminal, with no sandbox.
- For a shell the browser names only the width and the height. lzrprf opens the terminal, keeps its controlling end
  and copies what the shell prints to the browser. The browser is handed no end of the terminal. Code: `src/pty.rs`.
- For LZRGNT's model the browser names only the size and the file's length. lzrprf reads the release itself, checks the
  runtime file by file, and runs its own copies of the runtime and of the model from a folder the browser cannot reach:
  the model is cloned from the browser's download and checked by its SHA-256, so a later write by the browser never
  reaches the file the model reads. The model listens on one port of your Mac's loopback. The browser cannot reach that port: each question
  is a MODEL message, and lzrprf carries it to the model only once the model's own process holds the port. Code:
  `src/model.rs`.
- For the person's launchd jobs the browser names only a verb (`print`, `off`, `out`, `on`, `in`) and a job's label;
  lzrprf chooses every word of `launchctl`. Before `off` it reads the job's property list and program from launchd
  itself, names them in its own dialog and asks you; after your yes it records the list's path and SHA-256 in a folder
  the browser cannot reach. `in` loads again only that list, and only while it is unchanged and in a folder launchd
  reads your jobs from. The browser can never have launchd load a file it wrote. Code: `src/launchd.rs`.
- For the browser's look at your Mac it names a verb and plain values. `ps` runs in fixed forms; it gives the arguments of
  your own processes only, never another user's. `plutil` gets no path: lzrprf opens the property list itself, only a
  plain `.plist` file with one link in a `Library/LaunchAgents` or `Library/LaunchDaemons` folder, never through a link,
  and hands it over as plutil's input. `codesign` reads an application, or the program launchd names for a job, and no
  other file. Code: `src/look.rs`.
- `sips` and `avconvert` work in one folder that the browser created. The folder must not be a link.

## CONNECT, FIND

FIND looks up a host name. CONNECT opens a connection. Code: `src/connect.rs`, `src/lookup.rs`, `src/reach.rs`.

A macOS sandbox cannot express "public addresses only", so lzrprf checks every address itself:

- The host must be a plain host name. The port must be 1 to 65535.
- An address is checked when the name is looked up, and again when lzrprf connects.
- An address of your Mac or of your own network is refused.
- In a Tor window every connection goes to the Tor client on your Mac, and FIND is refused.
- At most 64 connections are open at once.

## lzrprf keeps every site's socket

Code: `src/carry.rs`.

1. The browser creates a local socket pair. It keeps one end and sends the other to lzrprf with CONNECT.
2. lzrprf connects to the website and keeps that socket.
3. Two threads copy the bytes between the website and the socket pair, and count them.
4. CONNECTED tells the browser which address was reached. From then on the request's number is the connection's
   handle.
5. ALLOW sets new byte limits. CARRIED returns the counts. CLOSED closes the connection.

The limits:

| | Down | Up |
|---|---|---|
| One ALLOW, at most | 64 GiB | 4 GiB |
| All connections of one window | 256 GiB | 16 GiB |

A connection that goes over a limit is closed.

## ASK

ASK is how lzrprf asks you a question. Code: `src/ask.rs`.

lzrprf shows a macOS dialog with its own text. The browser controls its own window, so a yes button drawn there
would prove nothing.

- Only the dialog's button counts as yes.
- A dialog that was closed, could not be shown, or got no answer in five minutes counts as no.
- Only one question is open at a time.

## PLACE

PLACE installs a newer release. Code: `src/place.rs`, `src/signed.rs`.

The browser downloads the release and hands it to lzrprf. lzrprf trusts none of it and checks:

1. The manifest has the right form.
2. Both signatures verify: one against the release key, one against an approval key. The public keys are in
   `src/signed.rs`.
3. The release is newer than the running one, and not expired.
4. The installer matches the SHA-256 in the manifest.
5. You say yes in lzrprf's dialog, which names the release number.

Then lzrprf writes its own copy of the installer and starts that copy. The installer runs for at most 30 minutes.

HOLDS checks a manifest's signature without installing anything.

## PROFILE

PROFILE creates, renames or removes a profile. Code: `src/profile.rs`.

- lzrprf asks you first. A question about removing a profile says what will be deleted.
- The work is done by a helper whose sandbox can reach only the profiles folder and has no network.
- A profile name is at most 32 characters, with no invisible characters and no quote mark.

## WINDOW, AGAIN

WINDOW opens another window. AGAIN restarts the browser. Code: `src/windows.rs`, `src/run.rs`.

- A new window goes through every check of a normal start.
- A tab that you move to a new window goes only to a window of the same kind and profile.
- The moved tab's address travels as a file descriptor. It is never on a command line, where other users of your
  Mac could read it.
- One window can open at most 32 more.

## WINDOW terminal

WINDOW with the kind `terminal` opens lzrprf's terminal window. The browser hands lzrprf one socket. Code:
`src/terminal.rs`, `window/terminal.js`.

- The browser draws on the socket a frame at a time: `F` with the size, rectangles (`R`), runs of text (`X`), the panes
  (`P` with a shell and its place), then `E`. lzrprf checks every line, with the limits of a page, before the window
  draws it.
- lzrprf refuses the whole frame if a line has another form, if a pane leaves the window, if two panes overlap, or if
  a pane shows a shell the browser did not start.
- Your keys go to one shell: the one whose pane you pressed in last. A frame with one pane shows the one shell your
  keys can go to. The browser cannot choose it.
- lzrprf draws the outline of that pane and its shell's number itself, last, over the frame, in a yellow the browser
  cannot use: any colour of the browser's near it (red, green and blue each within 64 of it) is drawn darker instead. So
  a frame cannot show you one shell while your keys go to another.
- lzrprf turns your keys, typed text and pastes into the bytes a terminal sends (`src/keys.rs`) and writes them to that
  shell alone. A paste loses every character that is never shown. The browser gets the window's size and nothing else
  of what you do.
- lzrprf sets the window's title. The window's text is part of lzrprf's program, so lzrprf's own checksum covers it.
- A browser has one terminal window at a time. When the window and the browser's drawing have both ended, the next can
  open.

## The names file

    Contents/Resources/layer-names

Some names that lzrprf enforces belong to the browser, for example which files in its state folder the browser
may write. The app carries them in this file, covered by the app's signature. The browser cannot write there.
Code: `src/names.rs`.

If the file is missing or damaged, no window opens. A damaged file can never make lzrprf allow more.
