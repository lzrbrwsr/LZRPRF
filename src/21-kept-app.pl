# VISIBILITY: LZRPRF-OPEN-SOURCE
# [C32] Kept apps have a broker-issued record. An address typed in an ordinary tab never gets one.
# SYNC: managed-projects/lzrbrwsr/architecture/lzrcht-discord-web.md
my @KEPT_APPS = ({
    name => 'discord',
    start => 'https://discord.com/app',
    hosts => { map { $_ => 1 } qw(discord.com gateway.discord.gg cdn.discordapp.com media.discordapp.net discord.gg) },
    socket_host => 'gateway.discord.gg',
    seconds => 86_400, requests => 1000, bytes => 128 * 1024 * 1024,    # MEASURED(Discord's /app asks for 372 scripts at once: 120 a minute refused its runtime, web.*.js, and drew a blank page, staging 2026-11-27)
    reply => 16 * 1024 * 1024, sockets => 2,
});

sub kept_app_discord {
    return if $INCOGNITO || $TOR_WANTED || $TOR_WINDOW || $TOR_SESSION;
    my ($spec) = @KEPT_APPS;
    my $folder = kept_app_folder($spec->{name}) or return;
    my $at = now();
    return { spec => $spec, folder => $folder, until => $at + $spec->{seconds}, minute => int($at / 60), requests => 0, bytes => 0, sockets => {} };
}

sub kept_app_valid {
    my ($app, $url) = @_;
    return if $INCOGNITO || $TOR_WANTED || $TOR_WINDOW || $TOR_SESSION;
    return unless $app->{spec} == $KEPT_APPS[0] && now() < $app->{until};
    my ($fit, $host) = address($url);
    return $fit && $app->{spec}{hosts}{$host};
}

sub kept_app_budget {
    my ($app, $requests, $bytes) = @_;
    my $at = now();
    my $spec = $app->{spec};
    return page_cap_refused($spec->{name}, 'lifetime', int($at - $app->{until} + $spec->{seconds}), $spec->{seconds}, 'seconds',
        'The kept-app session expired, so its request was refused.') if $at >= $app->{until};
    my $minute = int($at / 60);
    if ($app->{minute} != $minute) { @$app{qw(minute requests bytes)} = ($minute, 0, 0) }
    return page_cap_refused($spec->{name}, 'requests-per-minute', $app->{requests} + $requests, $spec->{requests}, 'requests',
        'The kept app would exceed its request allowance for this minute.') if $app->{requests} + $requests > $spec->{requests};
    return page_cap_refused($spec->{name}, 'bytes-per-minute', $app->{bytes} + $bytes, $spec->{bytes}, 'bytes',
        'The kept app would exceed its transfer allowance for this minute.') if $app->{bytes} + $bytes > $spec->{bytes};
    $app->{requests} += $requests;
    $app->{bytes} += $bytes;
    return 1;
}


sub kept_app_folder {
    my ($name) = @_;
    return unless $name =~ /\A[a-z]{1,16}\z/;
    my $path = $ROOT;
    for my $part ('cht', 'web', $name) {
        $path .= "/$part";
        mkdir $path, 0700;
        my @info = lstat $path;
        return unless @info && -d _ && $info[4] == $< && !($info[2] & 077);
    }
    return $path;
}

# Switch only the jar's state and files. The app never borrows the profile jar,
# its SSO provider store or the default directory.
sub kept_app_jar {
    my ($app, $work) = @_;
    local $JAR_FOLDER = $app->{folder};
    local ($JAR, $JAR_STARTS, $JAR_SAVED) = @{ $app->{jar} // [undef, 0, 0] };
    my $result = $work->();
    $app->{jar} = [$JAR, $JAR_STARTS, $JAR_SAVED];
    return $result;
}

# The kept application has a separate network route. Every request still passes
# the blocklist, content shield, checked address broker and TLS verification.
sub kept_app_request {
    my ($line) = @_;
    my ($method, $size, $type, $dest, $auth_bytes, $to) = $line =~
        m{\A=fetch (GET|HEAD|POST|PUT|PATCH|DELETE) (0|[1-9][0-9]{0,5}) (-|text/plain|application/x-www-form-urlencoded|application/json) (data|script|module|worker|frame|image) (?:auth ([1-9][0-9]{0,3}) )?([\x21-\x7e]{1,8192})\z};
    return unless $method;
    return page_cap_refused('kept-app', 'fetch-upload', $size, $LIVE_FETCH_UP, 'bytes',
        'The kept-app upload exceeded the relay limit.') if $size > $LIVE_FETCH_UP;
    return page_cap_refused('kept-app', 'fetch-authorization', $auth_bytes, 4096, 'bytes',
        'The kept-app authorization field exceeded the relay limit.') if ($auth_bytes // 0) > 4096;
    return if $method =~ /\A(?:GET|HEAD)\z/ && ($size || $type ne '-');
    return ($method, $size, $type, $dest, $auth_bytes // 0, $to);
}

sub kept_app_fetched {
    my ($live, $line, $body, $auth) = @_;
    my $app = $live->{kept_app};
    my ($method, $size, $type, $dest, $auth_bytes, $to) = kept_app_request($line);
    return live_replied($live, 403, '', '') unless $method && $size == length($body)
        && $auth_bytes == length($auth // '') && (!defined $auth || $auth =~ /\A[\x20-\x7e]+\z/)
        && !$INCOGNITO && !$TOR_WANTED && !$TOR_WINDOW && !$TOR_SESSION;
    my (undef, $status, undef, undef, $parts) = kept_app_response($app, $to, $method, $type, $body, $dest, 0, $app->{spec}{reply}, $auth);
    return live_replied($live, $parts ? @$parts : ($status, '', ''));
}

sub kept_app_response {
    my ($app, $to, $method, $type, $body, $dest, $nav, $maximum, $auth) = @_;
    my ($url, $host) = address($to);
    return (undef, 403) unless $url && $app->{spec}{hosts}{$host};
    # The app's CDN and other origins receive no account credential. The
    # script must ask for Discord's own API and cannot authorize a redirect here.
    return (undef, 403) if defined $auth && ($host ne 'discord.com' || $url !~ m{\Ahttps://discord\.com/api/} || $body =~ /\x00/);
    return (undef, 403) if listed($url) ||
        defined filter_said($url, $FILTER_DEST{$dest // 'data'} // $dest, 'discord.com') || shield_said($url) ne 'allow';
    return (undef, 403) unless kept_app_budget($app, 1, 0);
    my $remaining = $app->{spec}{bytes} - $app->{bytes};
    if ($remaining <= 0) {
        page_cap_refused($app->{spec}{name}, 'bytes-per-minute', $app->{bytes}, $app->{spec}{bytes}, 'bytes',
            'The kept app exhausted its transfer allowance for this minute.');
        return (undef, 403);
    }
    return (undef, 403) unless record("the kept app asked for $host ($method)");
    my ($where) = find($host);
    return (undef, 403) unless $where && !grep { $_->{own} } @$where;
    return (undef, 403) unless record("the kept app connects to $host at the first public address that answers: " . join(', ', map { $_->{text} } @$where));
    my $reserved = $remaining < $maximum ? $remaining : $maximum;
    return (undef, 403) unless kept_app_budget($app, 0, $reserved);
    my $ask = { method => $method, type => $type, body => $body, origin => 'https://discord.com', top => $app->{spec}{start}, kept_app => 1, authorization => $auth };
    my ($got, $why, $peer, $certs) = @{ kept_app_jar($app, sub {
        return [fetch($url, $where, $ask, $nav, [$reserved, $FETCH_SECONDS])];
    }) };
    page_cap_refused($app->{spec}{name}, 'fetch-reply', length($got), $reserved, 'bytes',
        'The kept-app reply exceeded its reserved transfer size.') if defined $got && length($got) > $reserved;
    return (undef, 0) if $why || !defined $got || length($got) > $reserved;    # a failed transfer can still consume its reservation
    $app->{bytes} -= $reserved - length($got);
    my $parts = live_parts($got, $method);
    return (undef, 0) unless $parts && record("$host answered the kept app with $parts->[0]: " . length($got) . ' bytes');
    if ($method eq 'POST' && $url =~ m{\Ahttps://discord\.com/api/(?:v[0-9]+/)?auth/logout(?:\?[^#]*)?\z} && $parts->[0] >= 200 && $parts->[0] < 300) {
        record('Discord signed out but its stored session could not be cleared') unless kept_storage_forget_app($app);
    }
    return ($got, $parts->[0], $peer, $certs, $parts);
}

sub kept_app_open_tab {
    my ($source) = @_;
    return unless $TABS[$TAB] == $source && $source->{cht};
    for my $i (0 .. $#TABS) {
        next unless $TABS[$i]{kept_app};
        tabbed('select', $i);
        return;
    }
    my $app = kept_app_discord() or return idle('Discord could not open its private kept-app store.');
    @WAY = ();
    $WENT = now();
    return kept_app_visit($source, $app->{spec}{start}, 'you opened Discord from LZRCHT', $app);
}

sub kept_app_visit {
    my ($tab, $typed, $how, $opening) = @_;
    my $app = $opening // $tab->{kept_app};
    my ($url, $host) = address($typed);
    return idle('This Discord tab opens Discord addresses only.') unless $url && kept_app_valid($app, $url) && $host =~ /\A(?:discord\.com|discord\.gg)\z/;
    my ($got, $status);
    for (0 .. 3) {
        ($got, $status) = kept_app_response($app, $url, 'GET', '-', '', 'document', 1, $FETCH_BYTES);
        return idle("Discord could not be opened (request status $status).") unless defined $got;
        last unless $status >= 300 && $status < 400;
        my (undef, $to) = redirected($got, $url);
        ($url, $host) = defined $to ? address($to) : ();
        return idle('The Discord redirect was refused.') unless $url && kept_app_valid($app, $url) && $host =~ /\A(?:discord\.com|discord\.gg)\z/;
    }
    return idle("Discord could not be opened (HTTP $status).") unless $status == 200;
    my $prior = live_of($tab);
    live_end($prior, 'its kept app went elsewhere', 1) if $prior;
    my $frame = "=sheets\n";
    my ($lines, undef, $paths, $said, $named, $live) = laid_out($url, $got, $frame, 1, $app);    # $said: the page's compatibility statement, judged from Discord's static page; the kept app brings its own WebSocket, so it is not shown (ticket 1539: it was the tab's title, "Not supported yet: WebSocket, favicon.")
    return idle('Discord could not draw its page.') unless $lines && $live;
    if (@$named) {
        my @sheets = map {
            my ($sheet, $status) = kept_app_response($app, "https://$host$_", 'GET', '-', '', 'stylesheet', 0, $SHEET_BYTES);
            $status == 200 ? $sheet : '';
        } @$named;
        if (grep { length } @sheets) {
            my $with = join(' ', '=sheets', map { length } @sheets) . "\n" . join('', @sheets);
            my @next = laid_out($url, $got, $with, 1, $app);
            if ($next[0] && $next[5]) {
                live_dropped($live);
                ($lines, $paths, $said, $live) = @next[0, 2, 3, 5];
                $frame = $with;
            } else { live_dropped($next[5]) }
        }
    }
    if ($opening) {
        cht_end($tab, 'Discord opened in this tab', 1);
        $tab->{kept_app} = $opening;
    }
    @$tab{qw(url title says)} = ($url, 'Discord', 'Discord in its kept-app tab.');
    if (($how // '') !~ /\Ayou (?:went (?:back|forward) to|reloaded)\z/) {
        splice @{ $tab->{visited} }, $tab->{at} + 1;
        push @{ $tab->{visited} }, $url;
        shift @{ $tab->{visited} } while @{ $tab->{visited} } > $VISITED;
        $tab->{at} = $#{ $tab->{visited} };
    }
    $SHOWN = { url => $url, host => $host, got => $got, frame => $frame, list => $lines, pictures => {},
        videos => [], sites => [], wide => $VIEW[0], scale => $VIEW_SCALE };
    live_kept($live, $tab, $lines, $paths, $host, {}, $lines, []);
    tab_shown();
    live_told();
    return;
}
