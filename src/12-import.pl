# VISIBILITY: LZRPRF-OPEN-SOURCE
# Importing bookmarks from another browser. "Import bookmarks..." in the cogwheel's menu opens the
# window's wizard: you choose a browser, then one of its profiles, and that profile is imported at
# once. Another browser's files are read by the reader alone: a fresh system perl running the few
# lines of $IMPORT_READER, started by lzrprf in a container of its own ($CONTAINER, and on top of it
# $IMPORT_ALLOWED), with no network, no writing and no program but itself. It may read these files
# under your home folder and nothing else of it:                                          [C15]
#   Chrome, Edge, Brave, Vivaldi   "Local State" (the names of the profiles) and each profile's "Bookmarks"
#   Firefox                        profiles.ini, a profile's bookmarkbackups folder and the *.jsonlz4 in it
#   Safari                         Library/Safari/Bookmarks.plist
# and it may look whether each browser's own folder, a profile's folder and the folders above them
# are there. It hands back each file whole on its standard output, a plain file of yours of one
# name (a hard link is refused: it may be any file of yours), no link and in no folder that is a
# link, of at most $IMPORT_BYTES. So whatever macOS
# lets LZRBRWSR read, lzrprf reads of another browser these files and nothing else: a profile's
# History or Login Data is refused to the reader by its container (selftest tries that).
# macOS asks nobody about these folders: from macOS 27 it keeps Chrome's and Firefox's (its
# Application Support protection) and, since long before, Safari's from every app that has no Full
# Disk Access, with no prompt an app can ask for. What lzrprf tries, short of Full Disk Access, is
# your choice in the system's Open panel: when the reader is kept out of a browser you chose other
# than Safari (whose files only Full Disk Access lets through), the window opens that panel at the
# browser's own folder with its button "Allow", once a browser in an import (sub import_kept).
# Allow on exactly that folder has the reader try again at once (sub import_allowed); another
# folder, or Cancel, ends in one sentence. Whether the panel opens from the window's container and
# whether Allow lets the reader through is for a real Mac to show: a panel that could not be shown
# is a line of the log (sub import_unshown), and the words say "try". What Allow sends lzrprf is only
# a word: the reader's container is the same before and after, and what changes is what macOS
# itself lets through. lzrprf never asks for Full Disk Access and never opens System Settings; an
# HTML file exported by the browser still works. An HTML file of
# yours (in Downloads, Desktop or Documents, or a path typed) is read by lzrprf itself.
# What any of these files says is read by LZRBRWSR alone, its bookmarks module run in the page
# container with no network and no file (sub import_asked): lzrprf knows no browser's format, and
# takes its answer only line by line in one neutral form, each line checked (sub import_tree).
# Firefox's places.sqlite would need a program (sqlite3) and is not read: its own backups hold the
# same bookmarks. Each bookmark goes through the checks a bookmark you add gets: its name through
# sub plain_name, its address through sub address (one lzrprf does not fetch is skipped and
# counted), at most $MARKS_MOST in all and folders at most $MARKS_DEEP deep, at most
# $IMPORT_FOLDERS folders and none without a bookmark in it (what does not fit is left out and
# counted), and it is written by sub mark_written and named last in its folder's
# order (sub order_set). The source's bookmarks bar goes into "Bookmarks bar", folders and all;
# each of its other top folders keeps its name at the top ("Other bookmarks", "Mobile bookmarks",
# "Bookmarks menu", "Reading List"). A bookmark whose folder and address are there already is
# passed over, so importing a profile twice adds nothing twice; folder names are compared as the
# disk compares them, without case, and a folder there already keeps the name it has. Nothing imported is fetched [C4]:
# a bookmark is fetched when you open it, as one you made.
my $IMPORT_BYTES = 32 * 1024 * 1024;      # DECLARED(the most of one file that is read: Chrome's own file for ten thousand bookmarks is about 3 MB)
my $IMPORT_NODES = 100_000;               # DECLARED(the most bookmarks and folders taken from one file: a hundred times $MARKS_MOST; the rest is left out)
my $IMPORT_DEPTH = 64;                    # DECLARED(the most folders inside folders read from one file: what is deeper is left out; four are kept)
my $IMPORT_NAME = 1024;                   # DECLARED(the longest name of a bookmark or a profile the application's answer may hold, in bytes) SYNC: LZRBRWSR src/bookmarks/mod.rs NAME_BYTES
my $IMPORT_ADDRESS = 32768;               # DECLARED(the longest address the application's answer may hold, in bytes: a longer one it sends empty, and it is counted as no address) SYNC: LZRBRWSR src/bookmarks/mod.rs ADDRESS_BYTES
my $IMPORT_LISTED = 1000;                 # DECLARED(the most profiles, and files asked about, in one answer of the application) SYNC: LZRBRWSR src/bookmarks/mod.rs LISTED
my $IMPORT_FOUND = 20;                    # DECLARED(the most bookmarks files the HTML step offers: the newest)
my $IMPORT_SECONDS = 30;                  # DECLARED(the most one step of the reader is given: 32 MiB from a disk takes well under a second)
my %BROWSERS = (chrome => ['Chrome', 'Library/Application Support/Google/Chrome'], edge => ['Edge', 'Library/Application Support/Microsoft Edge'],
    brave => ['Brave', 'Library/Application Support/BraveSoftware/Brave-Browser'], vivaldi => ['Vivaldi', 'Library/Application Support/Vivaldi'],
    firefox => ['Firefox', 'Library/Application Support/Firefox'], safari => ['Safari', 'Library/Safari'], file => ['HTML file', '']);
my @BROWSERS = qw(chrome edge brave firefox safari vivaldi);    # in the wizard's order; Vivaldi is the owner's pick of a sixth
my ($IMPORT_KEY, @IMPORT_FROM);           # the browser chosen; its profiles or files: [what the window shows, the file]
my $IMPORT_PROBE = 255;                   # DECLARED(Chrome names its profiles Default and Profile 1, 2, ... and never uses a number twice: when its Local State cannot be read, Profile 1 to this one are looked for, in one request of the reader, and the log names the bound)
my $IMPORT_PROFILES = 99;                 # DECLARED(the most profiles of one browser that are looked at and listed: the window takes a profile's number below 100; the rest are left out and said)
my $IMPORT_MORE = 0;                      # how many profiles of the browser chosen were left out
my $IMPORT_UNNAMED = '';                  # why the browser chosen had its profiles' names unread, said in the log; "" when they were read
my $IMPORT_FOLDERS = 1000;                # DECLARED(the most folders one import makes, as many as bookmarks fit: a folder past it is left out with what is in it, counted)
my %IMPORT_LIFTED;                        # "lzrprf try" alone: each browser whose own folder an Allow chose in this import, for the test's refusals that an Allow lifts
my ($IMPORT_ASKING, $IMPORT_AGAIN, %IMPORT_ASKED) = ('', '');    # the browser whose folder the Open panel asks for now, what is read again after Allow ("profiles" or a profile's number), and each browser asked for in this import
my %IMPORT_WHY = (refused => 'macOS kept it out', denied => 'its permissions do not let you read it', home => 'the path of your home folder holds a character the reader does not take', start => 'the reader could not start', missing => 'it is not there', link => 'it is a link, or a folder above it is, and lzrprf follows no link', other => 'it is not a plain file of yours', large => 'it is larger than 32 MiB', unread => 'LZRBRWSR did not read it', unreadable => 'it could not be read');

# The reader's container, on top of $CONTAINER (sub contain): HOME is your home folder, HOME_RE the
# same as a pattern. The patterns are the files above and no other; a name in them is any name
# without a slash, so they reach no folder deeper than the one named. One or two levels inside a
# browser's folder it may look at what is there (stat) only of a folder or a link, the profiles and
# the links the reader looks for; a file there, as Last Version or places.sqlite, it may not even
# see unless it is one of the files it reads.
my $IMPORT_ALLOWED = <<'END';
(allow file-read-metadata
  (literal (string-append (param "HOME") "/Library/Application Support"))
  (literal (string-append (param "HOME") "/Library/Application Support/Google"))
  (literal (string-append (param "HOME") "/Library/Application Support/BraveSoftware"))
  (literal (string-append (param "HOME") "/Library/Application Support/Google/Chrome"))
  (literal (string-append (param "HOME") "/Library/Application Support/Microsoft Edge"))
  (literal (string-append (param "HOME") "/Library/Application Support/BraveSoftware/Brave-Browser"))
  (literal (string-append (param "HOME") "/Library/Application Support/Vivaldi"))
  (literal (string-append (param "HOME") "/Library/Application Support/Firefox"))
  (literal (string-append (param "HOME") "/Library/Safari"))
  (require-all (require-any (vnode-type DIRECTORY) (vnode-type SYMLINK))
    (require-any
      (regex (string-append "^" (param "HOME_RE") "/Library/Application Support/(Google/Chrome|Microsoft Edge|BraveSoftware/Brave-Browser|Vivaldi)/[^/]+$"))
      (regex (string-append "^" (param "HOME_RE") "/Library/Application Support/Firefox/[^/]+(/[^/]+)?$")))))
(allow file-read*
  (regex (string-append "^" (param "HOME_RE") "/Library/Application Support/(Google/Chrome|Microsoft Edge|BraveSoftware/Brave-Browser|Vivaldi)/(Local State|[^/]+/Bookmarks)$"))
  (regex (string-append "^" (param "HOME_RE") "/Library/Application Support/Firefox/(profiles[.]ini|([^/]+/)?[^/]+/bookmarkbackups(/[^/]+[.]jsonlz4)?)$"))
  (literal (string-append (param "HOME") "/Library/Safari/Bookmarks.plist")))
END

# The reader: the most bytes of one file, the home folder, then requests, each "r:" (a file's
# bytes), "l:" (the names of the *.jsonlz4 in a folder) or "s:" (what is there: a folder, a file, a
# link or other) and a path. It says "reader" first, then for each "ok LENGTH", a line end and that
# many bytes, or "no WHY" and a line end. WHY "refused" is EPERM, which is how macOS keeps a folder
# out; "denied" is EACCES, a file's own permissions; "link" is a link, a file of more than one name
# (a hard link) or a folder on the way that is a link, as a browser's data folder moved elsewhere.
my $IMPORT_READER = <<'END';
use Fcntl qw(O_RDONLY O_NOFOLLOW O_NONBLOCK);
my ($most, $home) = (shift, shift);
binmode STDOUT;
my $why = sub { $!{EPERM} ? 'refused' : $!{EACCES} ? 'denied' : $!{ELOOP} ? 'link' : $!{ENOENT} || $!{ENOTDIR} ? 'missing' : 'unreadable' };
my $linked = sub { my $up = $_[0]; while ($up =~ s{/[^/]+\z}{} && length $up > length "$home/Library") { return 1 if lstat($up) && -l _ } return 0 };
print "reader\n";
for my $asked (@ARGV) {
    my ($do, $path) = $asked =~ m{\A([rls]):(/.*)\z}s or (print("no unreadable\n"), next);
    my ($out, $no);
    if ($do eq 's') { $out = lstat($path) ? (-l _ ? 'link' : -d _ ? 'folder' : -f _ ? 'file' : 'other') : undef; $no = $why->() unless defined $out }
    elsif ($do eq 'l') {
        if (!lstat $path) { $no = $why->() } elsif (!-d _) { $no = -l _ ? 'link' : 'other' }
        elsif (opendir my $in, $path) { $out = join "\n", sort grep { /\A[^.\/][^\/\n]{0,200}\.jsonlz4\z/ } readdir $in } else { $no = $why->() }
    } elsif (!sysopen my $in, $path, O_RDONLY | O_NOFOLLOW | O_NONBLOCK) { $no = $why->() }
    else {
        my @is = stat $in;
        if (!-f _ || $is[4] != $<) { $no = 'other' } elsif ($is[3] != 1) { $no = 'link' } elsif ($is[7] > $most) { $no = 'large' }
        else {
            my $got;
            $out = '';
            while (($got = sysread $in, $out, 1 << 20, length $out) && length $out <= $most) { }
            ($no, $out) = ('unreadable', undef) unless defined $got && length $out <= $most;
        }
    }
    ($out, $no) = (undef, 'link') if ($no // '') ne 'link' && $linked->($path);    # read or not: a folder on the way that is a link, even one that leads back inside the browser's folder, is a link, and nothing of it is taken
    print defined $out ? 'ok ' . length($out) . "\n$out" : "no $no\n";
}
END

sub import_home { $TRY ? "$ROOT/home" : $HOME }    # "lzrprf try": the test's own folder stands for the home folder

sub import_base { (abs_path(import_home()) // import_home()) . '/' . $BROWSERS{$_[0]}[1] }    # by the resolved path of your home folder, as the reader's container names it

sub import_reader {                       # what the reader said of each request: [the bytes, or undef and why]
    my @asked = @_;
    my $home = abs_path(import_home()) // '';
    my $none = sub { my ($why) = @_; return map { [undef, $why] } @asked };
    return $none->('home') unless $home =~ m{\A/[A-Za-z0-9 ._/+@,-]*\z};    # a home folder whose path a pattern could misread: nothing is read
    (my $pattern = $home) =~ s/([^A-Za-z0-9 \/_-])/[$1]/g;
    my $kept = '';                        # "lzrprf try" alone: the files its folder's "kept" names are refused to the reader as macOS refuses them (EPERM: looked at, not read), so that a test can stand for macOS
    if ($TRY && open my $list, '<', "$ROOT/kept") { $kept .= qq{(deny file-read-data (literal (string-append (param "HOME") "/$_")))\n} for grep { m{\A[A-Za-z0-9 ._/-]{1,300}\z} && !m{(?:^|/)\.\.?(?:/|$)} } map { my $line = s/\n\z//r; $line =~ s/^allowed:// && grep({ index($line, "$BROWSERS{$_}[1]/") == 0 } keys %IMPORT_LIFTED) ? () : $line } <$list> }    # a line "allowed:FILE" is refused only until an Allow on its browser's folder in this import, as macOS lifts its refusal for the folder chosen in the Open panel
    pipe(my $from, my $to) or return $none->('start');
    my $child = fork // return $none->('start');
    if (!$child) {
        close $from;
        become(undef, $to, undef, $FETCH_LIMITS, contain($IMPORT_ALLOWED . $kept, '/usr/bin/perl', '-D', "HOME=$home", '-D', "HOME_RE=$pattern"), '-e', $IMPORT_READER, $IMPORT_BYTES, $home, @asked);
    }
    close $to;
    my ($text, $until, $most) = ('', now() + $IMPORT_SECONDS, (grep { /^r:/ } @asked) * ($IMPORT_BYTES + 64) + 65536 * @asked);
    while ((my $left = $until - now()) > 0 && length $text <= $most) {
        my $ready = '';
        vec($ready, fileno $from, 1) = 1;
        select($ready, undef, undef, $left > 1 ? 1 : $left) > 0 or next;
        my $got = sysread($from, $text, 1 << 20, length $text);
        next if !defined $got && $!{EINTR};
        last unless $got;
    }
    close $from;
    ended($child, 2);
    return $none->('start') unless $text =~ /\Greader\n/gc;    # the reader did not start: no answer of it stands
    my @said;
    for (@asked) {
        if ($text =~ /\Gok (\d{1,9})\n/gc) { last if pos($text) + $1 > length $text; push @said, [substr($text, pos($text), $1)]; pos($text) += $1 }    # cut short: the file's own first bytes are never read as an answer
        elsif ($text =~ /\Gno (refused|denied|missing|link|other|large|unreadable)\n/gc) { push @said, [undef, $1] }
        else { last }
    }
    push @said, [undef, 'unreadable'] while @said < @asked;    # the reader ended before it said them all
    return @said;
}

sub import_read {                         # an HTML file's bytes, read by lzrprf itself, or nothing and why (a key of %IMPORT_WHY)
    my ($file) = @_;
    sysopen(my $in, $file, O_RDONLY | O_NOFOLLOW | O_NONBLOCK) or return (undef, $!{EPERM} ? 'refused' : $!{EACCES} ? 'denied' : $!{ELOOP} ? 'link' : 'missing');
    my @is = stat $in;
    return (undef, 'other') unless -f _ && $is[4] == $<;
    return (undef, 'link') if $is[3] != 1;    # a hard link: the same file by another name, which may be any file of yours
    return (undef, 'large') if $is[7] > $IMPORT_BYTES;
    my ($text, $got) = ('', 0);
    while (($got = sysread($in, $text, 1 << 20, length $text)) && length $text <= $IMPORT_BYTES) { }
    return (undef, 'unreadable') unless defined $got && length $text <= $IMPORT_BYTES;
    return $text;
}

# What another browser wrote is read by the application alone, by LZRBRWSR's bookmarks module
# (architecture/bookmarks.md in LZRBRWSR): lzrprf hands it a file's bytes in the page container, as
# a picture is handed over, with no network, no file and no other program [C1] [C3], and checks
# every line of its answer before anything is written or shown. Nothing here knows what a browser
# writes: a question names the browser and holds the file, an answer is lines of one form.
sub import_asked {                        # the application's answer to one question about a file: its lines without "end", or undef and why
    my ($question, $bytes) = @_;
    my ($word) = $question =~ /\A(=[a-z]+) / or return (undef, 'no question');
    my ($wrote, $why) = contained('bookmarks', "$question\n$bytes", undef, 0, 1);    # [C1] [C3] in the page container, as the tool is run
    return (undef, $why // 'it did not start') unless defined $wrote;
    return (undef, 'its answer was not in the form lzrprf takes') unless $wrote =~ /\A\Q$word\E\n(?:.*\n)?end\n\z/s;
    return [split /\n/, substr($wrote, 0, -4)];
}

sub import_tree {                         # a bookmarks answer, each line checked: (its bar, the rest, how many were left out, -1 when the work given one file ran out), or nothing
    my @lines = @{ $_[0] }[1 .. $#{ $_[0] }];
    return unless @lines >= 3 && $lines[0] eq 'bar';
    my ($over) = pop(@lines) =~ /\Aover (-1|0|[1-9][0-9]{0,8})\z/ or return;
    my (%part, $in, @open) = (bar => [], rest => []);
    my $nodes = 0;
    for my $line (@lines) {
        if ($line eq 'bar' || $line eq 'rest') {    # the bar, then the rest, each once
            return if ($in // '') eq 'rest' || ($line eq 'bar') == defined $in;
            ($in, @open) = ($line, $part{$line});
            next;
        }
        my ($kind, $depth, $name, $url) = $line =~ /\A([FB]) (0|[1-9][0-9]?) ([^\t\x00-\x1f\x7f]*)(?:\t([^\t\x00-\x1f\x7f]*))?\z/ or return;    # [C15] no tab, line break or other control character in a name or an address
        return if ($kind eq 'B') != defined $url || $depth > $#open || $depth > $IMPORT_DEPTH + 1 || length $name > $IMPORT_NAME || length($url // '') > $IMPORT_ADDRESS || ++$nodes > $IMPORT_NODES;    # inside the last folder one less deep, never deeper than the folders read and the top folder over them
        $#open = $depth;
        my $node = $kind eq 'F' ? { name => $name, kids => [] } : { name => $name, url => $url };
        push @{ $open[$depth] }, $node;
        push @open, $node->{kids} if $kind eq 'F';
    }
    return unless ($in // '') eq 'rest';
    return ($part{bar}, $part{rest}, $over);
}

sub import_profiles_of {                  # a browser's profiles that hold bookmarks: why none was found, or undef; then each [the name shown, the file]
    my ($key) = @_;
    my $base = import_base($key);
    if ($key eq 'safari') {
        my ($there) = import_reader("s:$base/Bookmarks.plist");
        return (undef, ['Safari', "$base/Bookmarks.plist"]) if defined $there->[0] || $there->[1] =~ /^(?:refused|denied|link)$/;    # kept out, or not a plain file: why is said when it is chosen
        return import_why($there);
    }
    if ($key eq 'firefox') {
        my ($ini) = import_reader("r:$base/profiles.ini");
        return $ini->[1] unless defined $ini->[0];
        my ($said, $why) = import_asked('=profiles firefox', $ini->[0]);
        return import_unread($key, $why // 'its answer holds more profiles than it may') unless $said && @$said <= $IMPORT_LISTED + 1;
        my @dirs;
        for (@$said[1 .. $#$said]) {
            my ($relative, $name, $path) = /\Aprofile ([01])\t([^\t\x00-\x1f\x7f]{0,2000})\t([^\t\x00-\x1f\x7f]{1,2000})\z/ or return import_unread($key, 'its answer was not in the form lzrprf takes');
            $path = index($path, "$base/") == 0 ? substr($path, length "$base/") : '' unless $relative;    # an absolute path is read only in Firefox's own folder
            push @dirs, [plain_name(length $name ? $name : $path), "$base/$path"] if $path =~ m{\A[^/.][^/]*(?:/[^/.][^/]*)?\z};
        }
        ($IMPORT_MORE, $#dirs) = (@dirs - $IMPORT_PROFILES, $IMPORT_PROFILES - 1) if @dirs > $IMPORT_PROFILES;
        my @lists = import_reader(map { "l:$_->[1]/bookmarkbackups" } @dirs);
        my @found = map { my ($newest) = reverse split /\n/, $lists[$_][0] // ''; $newest ? [$dirs[$_][0], "$dirs[$_][1]/bookmarkbackups/$newest"] : () } 0 .. $#dirs;    # the names come sorted, and begin with the day: the last is the newest
        return (@found ? undef : import_why(@lists), @found);
    }
    my ($state) = import_reader("r:$base/Local State");    # the names of the profiles, as the browser's own profile picker shows them
    my ($named, $unnamed) = defined $state->[0] ? import_named($key, $state->[0]) : ();
    if (!$named && ($state->[1] // '') eq 'refused' && !$IMPORT_ASKED{$key}) {    # macOS lets the reader see the profiles' files and not read the names: the Open panel asks first, so that after Allow the names are read with the rest
        noted("macOS kept lzrprf's reader out of $BROWSERS{$key}[0]'s Local State (EPERM), where the names of its profiles are, so the Open panel asks for $BROWSERS{$key}[0]'s folder before they are listed.");    # the line a real Mac's log shows of it
        return 'refused';
    }
    $IMPORT_UNNAMED = $named ? '' : defined $state->[0] ? $unnamed : $IMPORT_WHY{ $state->[1] };    # why the folders' names are shown, for the log
    $IMPORT_UNNAMED .= "; the profiles were looked for as Default and Profile 1 to Profile $IMPORT_PROBE" if !$named;
    my %shown = map { ($_->[0] => $_) } @{ $named // [] };
    my @dirs = $named ? map { $_->[0] } @$named : sort 'Default', map { "Profile $_" } 1 .. $IMPORT_PROBE;    # no names to read: the profiles are looked for by their usual folders
    ($IMPORT_MORE, $#dirs) = (@dirs - $IMPORT_PROFILES, $IMPORT_PROFILES - 1) if $named && @dirs > $IMPORT_PROFILES;    # folders looked for are counted once found
    my @there = import_reader(map { "s:$base/$_/Bookmarks" } @dirs);
    my $chars = sub { my ($text) = @_; utf8::decode($text); return $text };
    my @found = map {    # each as shown: the name and the address made plain first, so that two alike on the screen are alike here; a Bookmarks that is a link or no plain file is shown, and why it is not read is said when it is chosen
        my ($dir) = $dirs[$_];
        my ($name, $address) = $shown{$dir} ? @{ $shown{$dir} }[1, 2] : ($dir, '');
        ($there[$_][0] // '') =~ /^(?:file|link|other)$/ ? [plain_name($name, $dir), "$base/$dir/Bookmarks", length $address ? plain_name($address, '') : '', $dir] : ();
    } 0 .. $#dirs;
    ($IMPORT_MORE, $#found) = (@found - $IMPORT_PROFILES, $IMPORT_PROFILES - 1) if @found > $IMPORT_PROFILES;
    require Unicode::Normalize; my $alike = sub { lc Unicode::Normalize::NFC($chars->($_[0])) };    # composed and lower case: an a with a ring as one character or as two is the same name
    my %twice; $twice{ $alike->("$_->[0]\t$_->[2]") }++ for @found;
    require Unicode::Collate;
    my $order = Unicode::Collate->new(level => 2);    # by name as the browser's picker lists them, Å with A and ö with o
    @found = map { [$_->[1][0], $_->[1][1], $twice{ $alike->("$_->[1][0]\t$_->[1][2]") } > 1 ? $_->[1][3] : $_->[1][2]] }    # the account's address beside a name, and the folder only where two are alike in both
        sort { $order->cmp($a->[0][0], $b->[0][0]) || $order->cmp($a->[0][1], $b->[0][1]) || $a->[1][3] cmp $b->[1][3] }
        map { [[$chars->($_->[0]), $chars->($_->[2])], $_] } @found;
    return (@found ? undef : import_why($state, @there), @found);
}

sub import_named {                        # the profiles a Local State names, as the application read them: [[folder, name, address], ...], or undef and why they are not
    my ($key, $state) = @_;
    my ($said, $why) = import_asked("=profiles $key", $state);
    return (undef, "LZRBRWSR did not read it ($why)") unless $said;
    return (undef, $1) if @$said == 2 && $said->[1] =~ /\Aunnamed ([\x20-\x7e]{1,300})\z/;    # the application's words of why: plain ASCII, one line
    return (undef, "LZRBRWSR's answer holds more profiles than it may") if @$said > $IMPORT_LISTED + 1;
    my (@named, %seen);
    for (@$said[1 .. $#$said]) {
        my ($dir, $name, $address) = /\Aprofile ([A-Za-z0-9][A-Za-z0-9 ._-]{0,63})\t([^\t\x00-\x1f\x7f]{1,$IMPORT_NAME})\t((?:[^\s\@\x00-\x1f\x7f]{1,800}\@[^\s\@\x00-\x1f\x7f]{1,800})?)\z/ or return (undef, "LZRBRWSR's answer was not in the form lzrprf takes");
        return (undef, "LZRBRWSR's answer names a folder twice") if $seen{$dir}++;
        push @named, [$dir, $name, $address];
    }
    return \@named;
}

sub import_unread {                       # the application did not read a browser's list of profiles: said in the log, and why for the wizard
    my ($key, $why) = @_;
    noted("LZRBRWSR did not read $BROWSERS{$key}[0]'s list of profiles: $why.");
    return 'unread';
}

sub import_why { my %is = map { ($_->[1] // '') => 1 } @_; return (grep { $is{$_} } qw(home start refused denied link other large unreadable))[0] // 'missing' }    # why nothing was found, of the reader's answers: the weightiest

sub import_files {                        # the bookmarks files in Downloads, Desktop and Documents, the newest first: [the name shown, the file]
    my @found;
    for my $where (qw(Downloads Desktop Documents)) {
        opendir(my $in, import_home() . "/$where") or next;    # macOS may not let lzrprf look there: then nothing is found there
        for my $entry (grep { /^[^.].{0,200}\.html?\z/is } readdir $in) {
            my $file = import_home() . "/$where/$entry";
            my @is = lstat $file or next;
            next unless -f _ && $is[4] == $< && $is[7] <= $IMPORT_BYTES;
            sysopen(my $one, $file, O_RDONLY | O_NOFOLLOW | O_NONBLOCK) or next;
            defined sysread($one, my $head, 512) or next;
            push @found, [plain_name("$where/$entry"), $file, $is[9], $head];
        }
    }
    @found = sort { $b->[2] <=> $a->[2] || $a->[0] cmp $b->[0] } @found;
    $#found = $IMPORT_LISTED - 1 if @found > $IMPORT_LISTED;    # the newest are asked about; an older one past them is not offered
    return unless @found;
    my ($said, $why) = import_asked('=heads ' . @found, join '', map { length($_->[3]) . "\n$_->[3]" } @found);    # which are bookmarks files the application says: each file's first bytes, its length first
    my @is = $said && @$said == @found + 1 ? map { $said->[$_ + 1] =~ /\Ahead $_ ([01])\z/ ? $1 : -1 } 0 .. $#found : ();
    if (!@is || grep { $_ < 0 } @is) { noted('LZRBRWSR did not say which HTML files are bookmarks files (' . ($why // 'its answer was not in the form lzrprf takes') . '), so none is offered.'); return }
    @found = @found[grep { $is[$_] } 0 .. $#found];
    return @found[0 .. ($#found < $IMPORT_FOUND - 1 ? $#found : $IMPORT_FOUND - 1)];
}

sub import_sources {                      # the browsers on this Mac, by whether the reader finds each one's own folder (or macOS keeps it out, which means it is there), then an HTML file
    return import_refused("$UNKEPT, so it imports no bookmarks.") if $INCOGNITO;    # [C16]
    ($IMPORT_ASKING, %IMPORT_ASKED, %IMPORT_LIFTED) = ('');    # a new import: each browser may be asked for once again
    my @there = import_reader(map { 's:' . import_base($_) } @BROWSERS);
    my $why = import_why($there[0]);
    if ($why eq 'home' || $why eq 'start') {    # no browser can be looked at: said and logged, and an HTML file still works
        my $words = "No browser's bookmarks can be read: $IMPORT_WHY{$why}.";
        noted($words);
        window('import begin', "import source file $BROWSERS{file}[0]", 'import step source', "import refused $words");
        return idle($words);
    }
    window('import begin', (map { "import source $BROWSERS[$_] $BROWSERS{ $BROWSERS[$_] }[0]" } grep { defined $there[$_][0] || $there[$_][1] =~ /^(?:refused|denied|link)$/ } 0 .. $#BROWSERS), "import source file $BROWSERS{file}[0]", 'import step source');
    return idle('Choose a browser.');
}

sub import_profiles {
    return import_refused("$UNKEPT, so it imports no bookmarks.") if $INCOGNITO;    # [C16]
    my ($key) = @_;
    my $why;
    ($IMPORT_MORE, $IMPORT_UNNAMED) = (0, '');
    ($IMPORT_KEY, $why, @IMPORT_FROM) = ($key, $key eq 'file' ? (undef, import_files()) : import_profiles_of($key));
    return import_kept($key, 'profiles') if ($why // '') eq 'refused';
    return import_refused($why eq 'missing' ? "No profile of $BROWSERS{$key}[0] holds bookmarks." : "$BROWSERS{$key}[0] could not be read: $IMPORT_WHY{$why}.") if $key ne 'file' && !@IMPORT_FROM;
    my $unnamed = length $IMPORT_UNNAMED ? "$BROWSERS{$key}[0]'s profile names could not be read: folders are shown." : '';
    noted("$BROWSERS{$key}[0]'s profile names could not be read from its Local State: $IMPORT_UNNAMED. The profiles are shown by their folders' names.") if $unnamed;    # never silent: the log says why
    window('import begin', (map { "import profile $_ $IMPORT_FROM[$_][0]" . ($key ne 'file' && length $IMPORT_FROM[$_][2] ? "\t$IMPORT_FROM[$_][2]" : '') } 0 .. $#IMPORT_FROM), $unnamed ? "import note $unnamed" : (), 'import step profile');    # always shown, also when there is one; after a tab what tells two alike apart, the account's address or the folder
    return idle(join ' ', $key eq 'file' ? 'Choose a file, or type its path.' : $IMPORT_MORE ? "Choose a profile; $IMPORT_MORE more " . ($IMPORT_MORE == 1 ? 'was' : 'were') . ' left out.' : 'Choose a profile.', $unnamed || ());
}

sub import_refused { window("import refused $_[0]"); return idle($_[0]) }    # one sentence, in the wizard and in the strip

sub import_kept_out {                     # macOS keeps them out: what works, in one sentence; Safari's are let through by Full Disk Access alone, which lzrprf never asks for
    return "macOS keeps Safari's bookmarks out and offers no prompt for them; export them as an HTML file instead." if $_[0] eq 'safari';
    return "macOS keeps $BROWSERS{$_[0]}[0]'s bookmarks out with no prompt; if Privacy & Security, Files & Folders lists LZRBRWSR, switch it on there, or export an HTML file instead.";    # whether that switch reaches the reader is for a real Mac to show
}

sub import_kept {                         # macOS kept the reader out of a browser you chose: the window's Open panel asks for its folder, once a browser in an import
    my ($key, $again) = @_;
    my $folder = import_base($key);
    return import_refused(import_kept_out($key)) if $key eq 'safari' || $IMPORT_ASKED{$key}++ || $folder !~ m{\A/[\x20-\x7e]{1,1000}\z};
    ($IMPORT_ASKING, $IMPORT_AGAIN) = ($key, $again);
    window("import ask $key $folder");
    return idle("Choose Allow to let LZRBRWSR try to read $BROWSERS{$key}[0]'s bookmarks.");
}

sub import_cancelled { $IMPORT_ASKING = ''; return }    # the wizard closed with an Open panel asked for: its answer, if one comes, is "Choose the browser again."

sub import_unshown {                      # the window could not show the Open panel, or it closed before anyone could choose: one line of this window's log, so that a run on a real Mac says which
    my ($key, $how) = @_;
    noted("The Open panel for $BROWSERS{$key}[0]'s folder " . ($how eq 'failed' ? 'could not be shown' : 'closed at once, before anyone could choose') . ', so nothing was read.');
}

sub import_allowed {                      # the Open panel's answer: Allow on the folder asked for reads again at once; another folder, or Cancel (no path), ends in one sentence
    my ($key, $path) = @_;
    my $asked = $IMPORT_ASKING;
    $IMPORT_ASKING = '';
    return import_refused('Choose the browser again.') unless $key eq $asked;
    return import_profiles($key) if !defined $path && $IMPORT_AGAIN eq 'profiles';    # Cancel on the names: the profiles found are listed by their folders, said so, or why none can be read is said
    return import_refused(import_kept_out($key)) unless defined $path;
    $path =~ s{(?<=.)/+\z}{};
    my $folder = import_base($key);
    return import_refused("That is not $BROWSERS{$key}[0]'s own folder, so nothing was read.") unless $path eq $folder || $path eq (abs_path($folder) // $folder);
    $IMPORT_LIFTED{$key} = 1 if $TRY;      # only the try-mode stand-in of a refusal reads it
    return $IMPORT_AGAIN eq 'profiles' ? import_profiles($key) : import_go($key, $IMPORT_AGAIN);    # asked once: kept out again, it is said at once
}

sub import_path {                         # a bookmarks file typed as a path: in your home folder, by a path that does not climb out of it
    return import_refused("$UNKEPT, so it imports no bookmarks.") if $INCOGNITO;    # [C16]
    my ($path) = @_;
    $path =~ s/^\s+|\s+$//g;
    $path =~ s{^~/}{import_home() . '/'}e;
    return import_refused('That is not a path in your home folder.') unless index($path, import_home() . '/') == 0 && $path !~ m{(?:^|/)\.\.?(?:/|$)};
    ($IMPORT_KEY, @IMPORT_FROM) = ('file', [plain_name(substr($path, length(import_home()) + 1)), $path]);
    return import_go('file', 0);
}

sub import_plan {                         # what an import writes, in order: ['F', folder] and ['B', folder, name, address]; with what it counts and leaves out
    my ($bar, $rest, $over) = @_;
    my ($found) = marks_read();
    my $root = marks_root();
    my %had = map { (lc($_->[3]) . "\t$_->[2]" => 1) } @$found;    # each bookmark there already, by its folder, the case folded as the disk folds names, and its address as it is: two addresses that differ in case may be two pages
    my %plan = (steps => [], marks => 0, there => 0, twice => 0, skipped => 0, left => 0, over => $over);
    my ($room, $folders, %used, %planned, %disk) = ($MARKS_MOST - @$found, 0);
    my $named = sub {                     # a folder's name in a folder: the name a folder there has already, when the two differ in case alone
        my ($folder, $name) = @_;
        my $in = length $folder ? "$root/$folder" : $root;
        $disk{$in} //= do { my %on; if (opendir my $dir, $in) { for (sort readdir $dir) { $on{ lc $_ } //= $_ if !/^\./ && !-l "$in/$_" && -d _ } } \%on };
        return $disk{$in}{ lc $name } // $name;
    };
    my $walk; $walk = sub {               # the steps for these nodes in this folder; when $counting, what is in them is only counted
        my ($nodes, $folder, $level, $counting) = @_;
        my @steps;
        for my $node (@$nodes) {
            if ($node->{kids}) {
                if ($counting || $level >= $MARKS_DEEP || $folders >= $IMPORT_FOLDERS) { $walk->($node->{kids}, '', $level + 1, 1); next }    # too deep, or one folder too many: left out with what is in it
                my $base = substr($node->{name} =~ s/[^A-Za-z0-9 ._-]/_/gr =~ s/^[ .]+//r, 0, 60) =~ s/ +\z//r;
                $base = 'Folder' unless length $base;
                my $name = $named->($folder, $base);
                for (my $k = 2; $used{ lc "$folder/$name" }; $k++) { $name = $named->($folder, "$base $k") }    # two folders of one name in one place stay two
                $used{ lc "$folder/$name" } = 1;
                my $inner = length $folder ? "$folder/$name" : $name;
                $folders++;
                my @inside = $walk->($node->{kids}, $inner, $level + 1, 0);
                if (grep { $_->[0] eq 'B' } @inside) { push @steps, ['F', $inner], @inside } else { $folders-- }    # a folder is made only for a bookmark in it
            } else {
                my ($url) = address($node->{url});
                if (!$url) { $plan{skipped}++; next }
                my $key = lc($folder) . "\t$url";
                if ($counting) { $plan{left}++; next }
                if ($had{$key}) { $plan{there}++; next }
                if ($planned{$key}) { $plan{twice}++; next }
                if ($room <= 0) { $plan{left}++; next }
                ($room--, $planned{$key} = 1);
                push @steps, ['B', $folder, plain_name($node->{name}), $url];
                $plan{marks}++;
            }
        }
        return @steps;
    };
    $plan{steps} = [$walk->($bar, $BAR, 1, 0), $walk->($rest, '', 0, 0)];    # the other top folders, each under its own name at the top
    return \%plan;
}

sub import_go {                           # a profile or a file chosen: read, and imported at once
    return import_refused("$UNKEPT, so it imports no bookmarks.") if $INCOGNITO;    # [C16]
    my ($key, $n) = @_;
    my $from = $key eq ($IMPORT_KEY // '') ? $IMPORT_FROM[$n] : undef;
    return import_refused('Choose the browser again.') unless $from;
    my $source = $key eq 'file' || $key eq 'safari' ? $from->[0] : "$BROWSERS{$key}[0] ($from->[0])";    # Safari has one list of bookmarks
    busy("Importing from $source.");
    my ($text, $why) = $key eq 'file' ? import_read($from->[1]) : @{ (import_reader("r:$from->[1]"))[0] };
    return $key ne 'file' && $why eq 'refused' ? import_kept($key, $n) : import_refused("$source could not be read: $IMPORT_WHY{$why}.") unless defined $text;
    my ($said, $unasked) = import_asked("=bookmarks $key", $text);    # the browser's file read by the application alone
    return import_refused("$source was not read: LZRBRWSR did not run ($unasked).") unless $said;
    return import_refused("$source holds no bookmarks LZRBRWSR can read.") if @$said == 1;
    my ($bar, $rest, $over) = import_tree($said);
    return import_refused("Nothing was imported from $source: LZRBRWSR's answer was not in the form lzrprf takes.") unless $bar;
    my $plan = import_plan($bar, $rest, $over);
    my ($root, %order, @order_of) = (marks_root());
    mkdir $root, 0700 unless -e $root || -l $root;
    return import_refused("Nothing was imported: $root is not a folder of yours.") unless owned_folder($root);
    marks_into_bar();
    my ($written, $stopped) = (0, '');
    for my $step (@{ $plan->{steps} }) {
        my $dir = "$root/$step->[1]";
        my ($parent, $name);
        if ($step->[0] eq 'F') {
            my $made = !(-e $dir || -l $dir) && mkdir($dir, 0700);
            ($stopped = "$dir is not a folder of yours"), last unless owned_folder($dir);
            next unless $made;            # a folder there already keeps its place
            ($parent, $name) = $dir =~ m{\A(.*)/([^/]+)\z};
        } else {
            my $file = mark_file($dir, $step->[2]) or next;
            ($stopped = "a bookmark could not be written in $dir"), last unless mark_written($dir, $file, $step->[2], $step->[3]);
            $written++;
            ($parent, $name) = ($dir, basename($file));
        }
        push @order_of, $parent unless $order{$parent};
        push @{ $order{$parent} }, $name;
    }
    order_set($_, undef, @{ $order{$_} }) for @order_of;    # each folder's new names last in its order, in the source's order
    marks_told();
    window('import done');
    my @also = ($plan->{there} ? "$plan->{there} " . ($plan->{there} == 1 ? 'was' : 'were') . ' there already' : (), $plan->{twice} ? "$plan->{twice} appeared twice in it" : (),
        $plan->{skipped} ? ($plan->{skipped} == 1 ? '1 is not an address' : "$plan->{skipped} are not addresses") . ' lzrprf opens' : (), $plan->{left} ? "$plan->{left} did not fit" : (), $plan->{over} > 0 ? "the rest of it, past $IMPORT_NODES entries, was not read" : $plan->{over} ? 'the rest of it, past the work lzrprf gives one file, was not read' : ());    # each number counts bookmarks, and what its words say
    my $also = @also > 1 ? join(', ', @also[0 .. $#also - 1]) . " and $also[-1]" : $also[0];
    return idle("Imported $written " . ($written == 1 ? 'bookmark' : 'bookmarks') . " from $source" . (defined $also ? "; $also" : '') . (length $stopped ? ", then stopped: $stopped" : '') . '.');
}

