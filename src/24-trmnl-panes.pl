# VISIBILITY: LZRPRF-OPEN-SOURCE
# LZRTRMNL's panes, its tabs and its bar [C29]: lzrprf's side of them. The
# design of the window chrome (the tree of splits and how it is laid out, the
# bar, the strip, the menus, the keys, the dividers, focus, Equalise and the
# saved file's form) is LZRBRWSR's, in a process of its own: the workspace,
# a role of core-lzrbrwsr-trmnl (src/trmnl/workspace.rs), started like a
# pane's drawer, in $TRMNL_CONTAINER under its seal, one for each terminal
# browser tab. lzrprf keeps what needs your rights and nothing else: the
# shells and their terminals, each pane's container (24-trmnl.pl), the saved
# file, and the check of every line the workspace says.
#
# What lzrprf tells the workspace:
#   w            its role, the first frame after the seal
#   s W H        the page's size;  k N and N bytes: the saved file, read and
#                checked here, each pane's folder as @I (the I-th folder,
#                kept here), so no path reaches the workspace
#   c|g|x X Y    your press, drag, right press;  m ID: the item you chose of
#                the menu shown last, when it was offered as one to do;
#                t ID: a key of the window's terminal list (%TRMNL_KEYED)
#   + P / - P    pane P started / is gone;  e P: its shell ended;
#   n P [TITLE]  the title its program set, checked as text
# What it says, each line checked here, and a line of any other form ends the
# terminal as a pane container's does:
#   start P home | like Q | saved I   P one more than any before, at most
#                $TRMNL_ID, at most $TRMNL_PANES alive; Q's folder is the one
#                the system says of Q's shell, and saved folder I is resolved
#                (abs_path) and must be a folder you can open, else the home
#                folder (sub trmnl_folder)
#   close P, size P W H, focus P      P a pane started before
#   press P X Y, drag P X Y           an answer, once, to the press or drag
#                you made and lzrprf handed on just now, at that point in
#                P's placed rectangle: the workspace cannot make one up
#   menu X Y, item ID 0|1 or -, .     its words are lzrprf's (%TRMNL_SAID)
#   frame, laid lines and place P X Y W H, .   every line checked as a laid
#                line is (sub laid_run), each place inside the page; lzrprf
#                puts pane P's own rows there (sub trmnl_composed)
#   say CODE     a line for the window, by its name (%TRMNL_SAYS)
#   save N and N bytes   the file with @P where lzrprf writes pane P's folder,
#                read again by lzrprf's own reader and refused past
#                $TRMNL_SAVED bytes (sub trmnl_saved)
#   end          no pane is left
# Your keys, pastes, the wheel and copies never pass through the workspace:
# they go from lzrprf to the shell or the container of the pane it named
# last with focus (24-trmnl.pl).
my $TRMNL_PANES = 16;                     # the most panes in all its tabs together: each is a shell and a container of about 2 MB (DECLARED: src/trmnl/workspace.rs PANES)
my $TRMNL_ID = 65_535;                    # the last pane number (DECLARED: src/trmnl/workspace.rs MOST_ID)
my $TRMNL_SAVED = 65_536;                 # the most bytes of the saved file (DECLARED: src/trmnl/workspace.rs SAVED)
my $TRMNL_WS_LINE = 9000;                # the longest line the workspace may write: a laid line of the strip, with titles, is far shorter
my $TRMNL_FRAME = 600;                    # the most lines of one frame of the workspace's: its bar, strip, frames and places
my $TRMNL_MENU = 32;                      # the most lines of one menu
my %TRMNL_SAID = ('tab-new' => 'Add terminal tab', 'tab-close' => 'Close current terminal tab', save => 'Save tabs and views', forget => 'Forget saved tabs and views',
    'tab-next' => 'Next terminal tab', 'tab-prev' => 'Previous terminal tab', 'tab-left' => 'Move terminal tab left', 'tab-right' => 'Move terminal tab right',
    'split-right' => 'Split right', 'split-down' => 'Split down', 'close-pane' => 'Close pane', equalise => 'Equalise sizes', copy => 'Copy', paste => 'Paste',
    'focus-left' => 'Focus pane to the left', 'focus-right' => 'Focus pane to the right', 'focus-up' => 'Focus pane above', 'focus-down' => 'Focus pane below',
    'size-left' => 'Move divider left', 'size-right' => 'Move divider right', 'size-up' => 'Move divider up', 'size-down' => 'Move divider down');
my %TRMNL_KEYED = map { $_ => 1 } qw(split-right split-down close-pane focus-left focus-right focus-up focus-down size-left size-right size-up size-down equalise tab-new tab-close tab-next tab-prev tab-left tab-right save);    # DECLARED(the window's TRMNL_SHORTCUTS)
my %TRMNL_SAYS = ('no-split' => "No pane was added: LZRTRMNL holds $TRMNL_PANES panes at most, or this pane has no room for two.", 'no-tab' => "No terminal tab was added: LZRTRMNL holds $TRMNL_PANES panes at most.",
    'most-tabs' => 'LZRTRMNL holds 9 terminal tabs at most: close one to add another.', 'last-tab' => 'This is the last terminal tab of LZRTRMNL: close the browser tab to end it.');

sub trmnl_panes { my ($w) = @_; return map { $w->{panes}{$_} } sort { $a <=> $b } keys %{ $w->{panes} } }    # every pane of a workspace that is alive, in all its terminal tabs
sub trmnl_focus { my ($w) = @_; return $w->{panes}{ $w->{focus} // 0 } }    # the pane your keys go to

sub trmnl_page {                          # the page of a terminal: the window's page as it is, held to what a terminal is laid in
    my ($wide, $high) = @TRMNL_VIEW ? @TRMNL_VIEW : @VIEW;
    $wide = $wide < 240 ? 240 : $wide > 8192 ? 8192 : $wide;
    $high = $high < 160 ? 160 : $high > 8192 ? 8192 : $high;
    return ($wide, $high);
}

# A new workspace: its process started and told its role, the page's size and
# the saved file. Gives the workspace, or nothing and why in full. Its panes
# are started as it asks (sub trmnl_ws_line).
sub trmnl_workspace {
    my ($program, $why) = trmnl_program();
    return (undef, "LZRTRMNL could not be started: $why. No shell was started.") unless $program;
    my ($ws, $fault) = trmnl_started($program, undef);
    return (undef, "LZRTRMNL could not be started: $fault. No shell was started.") unless $ws;
    my $kept = trmnl_kept();
    my $w = { ws => $ws, panes => {}, next => 0, kept => $kept ? $kept->{folders} : [], list => [] };
    my ($wide, $high) = trmnl_page();
    $w->{page} = "$wide $high";
    my $text = $kept ? $kept->{handed} : '';
    trmnl_send($ws, "w\ns $wide $high\nk " . length($text) . "\n$text");
    noted('LZRTRMNL opened the tabs and views saved for this profile') if $kept;
    return $w;
}

sub trmnl_ws_tell { my ($w, $line) = @_; trmnl_send($w->{ws}, "$line\n") if $w->{ws}{to} }    # a line for the workspace

sub trmnl_relaid {                        # the page's size, told to the workspace when it changed: it lays its tabs out again and says the new frame
    my ($tab) = @_;
    my $w = $tab->{trmnl} or return;
    my ($wide, $high) = trmnl_page();
    return if "$wide $high" eq $w->{page};
    $w->{page} = "$wide $high";
    trmnl_ws_tell($w, "s $wide $high");
}

# What the window says of a press, a drag, a right press, an item of a menu
# and a key of the list, in a terminal's tab, handed to the workspace.
sub trmnl_pressed {
    my ($tab, $what) = @_;
    my $w = $tab->{trmnl} or return;
    if ($what =~ /^(click|drag|context) ([0-9]{1,5}) ([0-9]{1,5})$/) {
        my ($kind, $x, $y) = ({ click => 'c', drag => 'g', context => 'x' }->{$1}, 0 + $2, 0 + $3);
        $w->{pointer} = $kind eq 'x' ? undef : [$kind eq 'c' ? 'press' : 'drag', $x, $y];    # the one press or drag it may answer
        return trmnl_ws_tell($w, "$kind $x $y");
    }
    if ($what =~ /^menu ([a-z-]+)$/) {    # only what the menu shown last offered as one that can be done, and once
        my ($id, $offered) = ($1, delete $w->{offered});
        return unless $offered && $offered->{$id};
        if ($id eq 'forget') { unlink trmnl_file(); return aside('The saved tabs and views were forgotten: LZRTRMNL opens one shell from now on.') }
        return trmnl_ws_tell($w, "m $id");
    }
    if ($what =~ /^tkey ([a-z-]+)$/ && $TRMNL_KEYED{$1}) { return trmnl_ws_tell($w, "t $1") }
}

sub trmnl_folder {                        # [C29] a folder a pane's shell is to start in, as the system resolves it: an absolute path of no control character that is a folder you can open; nothing (the home folder) else
    my ($cwd) = @_;
    return unless defined $cwd && $cwd =~ m{\A/[^\x00-\x1f\x7f]{0,1023}\z};
    my $real = abs_path($cwd) // return;
    return unless $real =~ m{\A/[^\x00-\x1f\x7f]{0,1023}\z} && $real !~ m{(?:\A|/)\.\.?(?:/|\z)} && -d $real && opendir(my $dh, $real);
    return $real;
}

# What the workspace drew, line by line, each checked; a block (a menu, a
# frame, the bytes of a file to save) gathered whole first.
sub trmnl_ws_read {
    my ($tab, $w) = @_;
    my $ws = $w->{ws};
    my $got = sysread($ws->{from}, $ws->{heard}, 262_144, length $ws->{heard});
    return if !defined $got && ($!{EAGAIN} || $!{EINTR});
    return trmnl_end($tab, 'its workspace ended') unless $got;
    trmnl_ws_heard($tab, $w);
}

sub trmnl_ws_heard {
    my ($tab, $w) = @_;
    my $ws = $w->{ws};
    while ($tab->{trmnl}) {
        if (my $save = $ws->{save}) {     # the bytes of a file to save, counted
            return if length $ws->{heard} < $save;
            delete $ws->{save};
            trmnl_saved($tab, substr($ws->{heard}, 0, $save, '')) or return trmnl_end($tab, 'its workspace handed a file of no form');
            next;
        }
        my $end = index($ws->{heard}, "\n");
        if ($end < 0) { return trmnl_end($tab, 'its workspace wrote a line too long') if length $ws->{heard} > $TRMNL_WS_LINE; return }
        my $line = substr($ws->{heard}, 0, $end + 1, '');
        chop $line;
        return trmnl_end($tab, 'its workspace wrote a line too long') if length $line > $TRMNL_WS_LINE;
        my $why = trmnl_ws_line($tab, $w, $line);
        return trmnl_end($tab, "its workspace $why") if defined $why;
    }
}

sub trmnl_started_before { my ($w, $p) = @_; return $p =~ /^[1-9][0-9]{0,4}$/ && $p <= $w->{next} }    # a pane number the workspace asked for before

sub trmnl_ws_line {                       # [C29] one line of the workspace, checked and done: nothing, or what was wrong with it
    my ($tab, $w, $line) = @_;
    my ($wide, $high) = split / /, $w->{page};
    if (my $block = $w->{block}) {
        return 'wrote a block too long' if @{ $block->{lines} } >= ($block->{kind} eq 'menu' ? $TRMNL_MENU : $TRMNL_FRAME);
        if ($line ne '.') { push @{ $block->{lines} }, $line; return }
        delete $w->{block};
        return $block->{kind} eq 'menu' ? trmnl_menu_offered($w, $block) : trmnl_framed($tab, $w, $block->{lines});
    }
    if ($line =~ /^start ([1-9][0-9]{0,4}) (home|like ([1-9][0-9]{0,4})|saved (0|[1-9][0-9]?))$/) {
        my ($p, $from, $q, $i) = (0 + $1, $2, $3, $4);
        return 'asked for a pane of a number used before' unless $p > $w->{next} && $p <= $TRMNL_ID;
        return 'asked for a pane of another' if defined $q && !trmnl_started_before($w, $q);
        return 'asked for a folder it was not handed' if defined $i && $i >= @{ $w->{kept} };
        $w->{next} = $p;
        if (trmnl_panes($w) >= $TRMNL_PANES) { aside("No pane was added: LZRTRMNL holds $TRMNL_PANES panes at most."); trmnl_ws_tell($w, "- $p"); return }
        my $cwd = defined $q ? ($w->{panes}{$q} ? trmnl_cwd($w->{panes}{$q}) : undef) : defined $i ? $w->{kept}[$i] : undef;
        my ($program, $why) = trmnl_program();
        my ($t, $fault) = $program ? trmnl_started($program, trmnl_folder($cwd)) : (undef, $why);
        if (!$t) { $w->{why} = $fault; aside("No pane was added: $fault."); trmnl_ws_tell($w, "- $p"); return }
        $t->{id} = $p;
        $w->{panes}{$p} = $t;
        trmnl_ws_tell($w, "+ $p");
        return;
    }
    if ($line =~ /^(close|focus) ([1-9][0-9]{0,4})$/) {
        my ($what, $p) = ($1, 0 + $2);
        return "named a pane it never started" unless trmnl_started_before($w, $p);
        my $t = $w->{panes}{$p} or return;    # gone already: what it said of it on the way is let go
        if ($what eq 'close') { trmnl_pane_end($t); delete $w->{panes}{$p}; return }
        $w->{focus} = $p;
        trmnl_retitled($tab);
        return;
    }
    if ($line =~ /^size ([1-9][0-9]{0,4}) ([1-9][0-9]{0,3}) ([1-9][0-9]{0,3})$/) {
        my ($p, $pw, $ph) = (0 + $1, 0 + $2, 0 + $3);
        return 'named a pane it never started' unless trmnl_started_before($w, $p);
        return 'sized a pane past the page' if $pw > $wide || $ph > $high;
        my $t = $w->{panes}{$p} or return;
        $t->{rect} = [0, 0, $pw, $ph];
        trmnl_sized($t);
        return;
    }
    if ($line =~ /^(press|drag) ([1-9][0-9]{0,4}) (0|[1-9][0-9]{0,3}) (0|[1-9][0-9]{0,3})$/) {    # an answer to the press or drag you made, never one of its own
        my ($what, $p, $x, $y) = ($1, 0 + $2, 0 + $3, 0 + $4);
        my $pointer = delete $w->{pointer};
        return "said a $what that was not yours" unless $pointer && $pointer->[0] eq $what && trmnl_started_before($w, $p);
        my ($px, $py, $pw, $ph) = @{ $w->{placed}{$p} // return "said a $what in a pane it did not place" };
        my ($ax, $ay) = ($pointer->[1] - $px, $pointer->[2] - $py);
        ($ax, $ay) = ($ax < 0 ? 0 : $ax >= $pw ? $pw - 1 : $ax, $ay < 0 ? 0 : $ay >= $ph ? $ph - 1 : $ay);
        return "said a $what at another point than yours" unless $ax == $x && $ay == $y;
        return "said a press outside its pane" if $what eq 'press' && ($pointer->[1] < $px - 2 || $pointer->[2] < $py - 2 || $pointer->[1] >= $px + $pw + 2 || $pointer->[2] >= $py + $ph + 2);
        my $t = $w->{panes}{$p} or return;
        return if $t->{ended} || !$t->{to};
        $t->{pressed}++ if $what eq 'press' && $t->{mouse} && $t->{pressed} < 8;    # a press of yours while the shell asked for presses: its container may answer it with =mouse once (sub trmnl_reported)
        trmnl_send($t, ($what eq 'press' ? 'p' : 'g') . " $x $y\n");
        return;
    }
    if ($line =~ /^menu (0|[1-9][0-9]{0,3}) (0|[1-9][0-9]{0,3})$/) {
        return 'offered a menu outside the page' unless $1 < $wide && $2 < $high;
        $w->{block} = { kind => 'menu', x => 0 + $1, y => 0 + $2, lines => [] };
        return;
    }
    if ($line eq 'frame') { $w->{block} = { kind => 'frame', lines => [] }; return }
    if ($line =~ /^say ([a-z-]+)$/ && $TRMNL_SAYS{$1}) { aside($TRMNL_SAYS{$1}) if $tab == $TABS[$TAB]; return }
    if ($line =~ /^save (0|[1-9][0-9]{0,5})$/) {
        return 'handed a file too long' if $1 > $TRMNL_SAVED;
        $w->{ws}{save} = 0 + $1 or return 'handed an empty file';
        return;
    }
    if ($line eq 'end') { trmnl_end($tab, defined $w->{why} ? "a pane could not be started: $w->{why}" : 'no pane of it was left'); return }
    return 'wrote a line of no form';
}

sub trmnl_menu_offered {                  # a menu the workspace offers, handed to the window with lzrprf's words; the items the window may say back kept until the next menu or the item chosen
    my ($w, $block) = @_;
    my @items;
    for (@{ $block->{lines} }) {
        if ($_ eq '-') { push @items, '-'; next }
        my ($id, $can) = /^item ([a-z-]+) ([01])$/ or return 'offered an item of no form';
        return 'offered an item lzrprf does not know' unless $TRMNL_SAID{$id};
        $can = -e trmnl_file() ? 1 : 0 if $id eq 'forget';    # whether there is a file to forget is lzrprf's to say
        push @items, [$id, $can];
    }
    $w->{offered} = { map { ref && $_->[1] ? ($_->[0] => 1) : () } @items };
    window("trmnlmenu $block->{x} $block->{y}\t" . join("\t", map { ref ? "$_->[0]|$TRMNL_SAID{$_->[0]}|$_->[1]" : '-' } @items));
    return;
}

sub trmnl_framed {                        # [C29] [C9] a frame of the workspace: its laid lines checked as every laid line is, its places inside the page, kept to be drawn with the panes' rows (sub trmnl_composed)
    my ($tab, $w, $lines) = @_;
    my ($wide, $high) = split / /, $w->{page};
    my (@template, @laid, %placed);
    no warnings 'utf8';
    for (@$lines) {
        if (/^place ([1-9][0-9]{0,4}) (0|[1-9][0-9]{0,3}) (0|[1-9][0-9]{0,3}) ([1-9][0-9]{0,3}) ([1-9][0-9]{0,3})$/) {
            my ($p, @rect) = (0 + $1, 0 + $2, 0 + $3, 0 + $4, 0 + $5);
            return 'placed a pane it never started' unless trmnl_started_before($w, $p);
            return 'placed a pane outside the page' unless $rect[0] + $rect[2] <= $wide && $rect[1] + $rect[3] <= $high;
            return 'placed a pane twice' if $placed{$p}++;
            push @template, [$p, @rect];
            next;
        }
        my $chars = $_;
        return 'drew a line that is not text' unless utf8::decode($chars) && $chars =~ /^[RX]/;
        push @laid, $chars;
        push @template, \$laid[-1];
    }
    my $state = { wide => $wide, high => $high, text => 0, pixels => 0, rows => 0, row_bytes => 0, row_chars => 0, count => {}, tile => {} };
    return 'drew a line that is not fit' unless !@laid || laid_run(\@laid, 0, $#laid, $state, [], []);
    utf8::encode($_) for @laid;
    $w->{template} = [map { ref eq 'SCALAR' ? $$_ : $_ } @template];
    $w->{placed} = { map { ($_->[0] => [@$_[1 .. 4]]) } grep { ref } @{ $w->{template} } };
    $w->{tally} = [$state->{count}{R} // 0, $state->{count}{X} // 0, $state->{text}];
    trmnl_drawn($tab);
    return;
}

# The page of a workspace: its frame, with each pane's own rows moved to where
# it is placed and cut to it. Within a laid page's bounds: a row that would
# take the page past them is left out, and the window is told so once. Gives
# the list, and whether a row was left out.
sub trmnl_composed {
    my ($w) = @_;
    my ($wide, $high) = split / /, $w->{page};
    my @list = ("L${wide}x$high");
    return (\@list, 0) unless $w->{template};
    my ($r, $x, $text) = @{ $w->{tally} };
    ($r, $x, $text) = ($r + 1, $x, $text + length $list[0]);
    my $cut = 0;
    for my $line (@{ $w->{template} }) {
        if (!ref $line) { push @list, $line; next }
        my ($p, @rect) = @$line;
        my $t = $w->{panes}{$p} or next;
        my $at = "@rect";
        @$t{qw(moved moved_at)} = ([], $at) if ($t->{moved_at} // '') ne $at;
        for my $n (0 .. $#{ $t->{rows} // [] }) {
            my ($row, $tally) = ($t->{rows}[$n], $t->{tally}[$n]);
            next unless $row && $tally;
            if ($r + $tally->[0] > $LAID{R} || $x + $tally->[1] > $LAID{X} || $text + $tally->[2] > $ALL_TEXT) { $cut = 1; next }
            ($r, $x, $text) = ($r + $tally->[0], $x + $tally->[1], $text + $tally->[2]);
            push @list, @{ $t->{moved}[$n] //= trmnl_moved($row, @rect) };
        }
    }
    return (\@list, $cut);
}

sub trmnl_moved {                         # the lines of a pane's row moved to where its rectangle stands, and cut to it
    my ($lines, $x0, $y0, $wide, $high) = @_;
    my @moved;
    for (@$lines) {
        if (/^R([0-9]+),([0-9]+),([0-9]+),([0-9]+),([0-9a-f]{8})$/) {
            my ($x, $y, $w, $h) = ($1, $2, $3, $4);
            next if $x >= $wide || $y >= $high;
            $w = $wide - $x if $x + $w > $wide;
            $h = $high - $y if $y + $h > $high;
            push @moved, 'R' . ($x + $x0) . ',' . ($y + $y0) . ",$w,$h,$5";
        }
        elsif (/^X([0-9]+),([0-9]+),(.*)\z/s) { push @moved, 'X' . ($1 + $x0) . ',' . ($2 + $y0) . ",$3" unless $1 >= $wide || $2 > $high }
    }
    return \@moved;
}

sub trmnl_retitled {                      # the browser tab's title: the title the focused pane's program set, or LZRTRMNL
    my ($tab) = @_;
    my $w = $tab->{trmnl} or return;
    my $focus = trmnl_focus($w);
    my $title = ($focus && $focus->{title}) // 'LZRTRMNL';
    return if $title eq ($tab->{title} // '');
    $tab->{title} = $title;
    my ($n) = grep { $TABS[$_] == $tab } 0 .. $#TABS;
    window("title $n $title") if defined $n;
}

# Saving and reading the tabs and views. The file is lines of one form each:
#   lzrtrmnl 1
#   at N                      the terminal tab shown, from 0
#   tab NUMBER FOCUS          a terminal tab, in its order: its number, and its focused pane among its panes, from 0
#   split right|down SHARE    a split, its first part's share in ten-thousandths (1 to 9999), then its two parts
#   pane FOLDER               a pane: its shell's working folder, its bytes outside A-Z a-z 0-9 / . _ ~ + - as %XX, or - for none
#   end
# The workspace writes it with "pane @P" for each pane; lzrprf writes each
# pane's folder there, as the system says it of its shell, and reads the whole
# again with its own reader before it is written.
sub trmnl_file { return "$DIR/trmnl" }    # in this profile's own folder: never in an incognito or Tor window, where no terminal opens

sub trmnl_cwd {                           # the folder a pane's shell works in now, as the system says it (proc_pidinfo, PROC_PIDVNODEPATHINFO, for a process of yours: no question is asked); the folder it was started in when it cannot say
    my ($t) = @_;
    return $t->{cwd} unless $t->{shell};
    my $info = "\0" x 2352;               # struct proc_vnodepathinfo: the working folder's vnode_info (152 bytes) and its path (1024), then the root's
    return $t->{cwd} unless syscall(336, 2, $t->{shell}, 9, 0, $info, 2352) == 2352;    # proc_info, PROC_INFO_CALL_PIDINFO, PROC_PIDVNODEPATHINFO
    my $cwd = unpack 'Z*', substr($info, 152, 1024);
    return $cwd =~ m{\A/[^\x00-\x1f\x7f]{0,1023}\z} && -d $cwd ? $cwd : $t->{cwd};
}

sub trmnl_saved {                         # [C29] Save tabs and views: the file the workspace handed, each @P its pane's folder, read again and written into the plain file trmnl of this profile's folder in place of what was there. False when it is of no form
    my ($tab, $text) = @_;
    my $w = $tab->{trmnl};
    return 0 unless $text =~ /\n\z/;
    my @lines = split /\n/, $text;
    for (@lines) {
        next unless /^pane /;    # every pane line is the workspace's @P, never a folder it wrote: only lzrprf fills the folders
        my ($p) = /^pane @([1-9][0-9]{0,4})$/ or return 0;
        return 0 unless trmnl_started_before($w, $p);
        my $cwd = $w->{panes}{$p} ? trmnl_cwd($w->{panes}{$p}) : undef;
        $_ = 'pane ' . (defined $cwd ? $cwd =~ s/([^A-Za-z0-9\/._~+-])/sprintf '%%%02X', ord $1/ger : '-');
    }
    my $kept = trmnl_read_saved(@lines) or return 0;
    if (length(join "\n", @lines, '') > $TRMNL_SAVED) { aside("The tabs and views were not saved: their file would be longer than $TRMNL_SAVED bytes. Nothing was changed."); return 1 }
    my $file = trmnl_file();
    unlink "$file.new";
    if (!(put("$file.new", O_EXCL, @lines) && rename("$file.new", $file))) { aside('The tabs and views could not be saved: their file could not be written. Nothing was changed.'); return 1 }
    synced();
    my $tabs = @{ $kept->{tabs} };
    my $panes = @{ $kept->{folders} };
    noted("LZRTRMNL saved $tabs terminal tabs and $panes panes for this profile");
    aside('Saved ' . ($tabs == 1 ? '1 terminal tab' : "$tabs terminal tabs") . ' and ' . ($panes == 1 ? '1 pane' : "$panes panes") . ', with their folders: LZRTRMNL opens them so the next time.') if $tab == $TABS[$TAB];
    return 1;
}

sub trmnl_kept {                          # the tabs and views saved for this profile, read and checked: { at, tabs, folders, handed (the file with each folder as @I) }; nothing when there are none or they are not of their one form
    sysopen(my $in, trmnl_file(), O_RDONLY | O_NOFOLLOW | O_NONBLOCK) or return;
    my @is = stat $in;
    return unless -f _ && $is[4] == $< && $is[7] <= $TRMNL_SAVED;
    my $text = '';
    while (length $text <= $TRMNL_SAVED) { my $got = sysread($in, $text, 16_384, length $text); last unless $got }
    my @lines = split /\n/, $text;
    my $kept = length $text <= $TRMNL_SAVED && $text =~ /\n\z/ ? trmnl_read_saved(@lines) : undef;
    aside('The saved tabs and views could not be read, so LZRTRMNL opened one shell.') unless $kept;
    return unless $kept;
    my $i = 0;
    my @folders;
    for (@lines) { next unless /^pane (.*)\z/s; push @folders, $1; $_ = $1 eq '-' ? 'pane -' : 'pane @' . $i++ }
    $kept->{folders} = [map { my $f = $_; $f =~ s/%([0-9A-F]{2})/chr hex $1/ge; $f } grep { $_ ne '-' } @folders];
    $kept->{handed} = join "\n", @lines, '';
    return $kept;
}

sub trmnl_read_saved {                    # the saved lines, checked: { at, tabs => [{ number, focus, tree }], folders => [every pane's, in order] }, or nothing
    my @lines = @_;
    return unless @lines >= 5 && shift(@lines) eq 'lzrtrmnl 1' && pop(@lines) eq 'end';
    my ($at) = shift(@lines) =~ /^at ([0-8])$/ or return;
    my ($panes, @tabs, %numbers, @folders) = (0);
    while (@lines) {
        my ($number, $focus) = shift(@lines) =~ /^tab ([1-9]) (0|[1-9][0-9]?)$/ or return;
        return if $numbers{$number}++ || @tabs >= 9;
        my $tree = trmnl_tree_read(\@lines, \$panes, 0, \@folders) or return;
        return unless $focus < trmnl_tree_panes($tree);
        push @tabs, { number => 0 + $number, focus => 0 + $focus, tree => $tree };
    }
    return unless $at < @tabs;
    return { at => 0 + $at, tabs => \@tabs, folders => \@folders };
}

sub trmnl_tree_panes { my ($node) = @_; return $node->{split} ? trmnl_tree_panes($node->{a}) + trmnl_tree_panes($node->{b}) : 1 }    # how many panes a saved tree holds

sub trmnl_tree_read {                     # one tree of the saved lines, taken from their front: a split and its two parts, or a pane; nothing past $TRMNL_PANES panes
    my ($lines, $panes, $depth, $folders) = @_;
    return if $depth >= $TRMNL_PANES || !@$lines;
    my $line = shift @$lines;
    if ($line =~ /^split (right|down) ([1-9][0-9]{0,3})$/) {
        my ($way, $share) = ($1, 0 + $2);
        my $a = trmnl_tree_read($lines, $panes, $depth + 1, $folders) or return;
        my $b = trmnl_tree_read($lines, $panes, $depth + 1, $folders) or return;
        return { split => $way, share => $share, a => $a, b => $b };
    }
    my ($said) = $line =~ m{^pane (-|/[A-Za-z0-9/._~+%-]{0,3071})$} or return;
    return if ++$$panes > $TRMNL_PANES;
    push @$folders, undef;
    return { cwd => undef } if $said eq '-';
    (my $cwd = $said) =~ s/%([0-9A-F]{2})/chr hex $1/ge;
    return unless $cwd =~ m{\A/[^\x00-\x1f\x7f]{0,1023}\z};
    $folders->[-1] = $cwd;
    return { cwd => $cwd };
}
