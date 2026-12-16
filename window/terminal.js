// CONFORMS(d4c1b9562cf2)
// VISIBILITY: LZRPRF-OPEN-SOURCE
// lzrprf's terminal window. It draws the lines lzrprf hands it, each already checked by lzrprf (src/lines.rs): a
// rectangle and a run of text, nothing else. Every key, paste and press you make goes to lzrprf alone, which turns it
// into the bytes your shell receives (src/keys.rs). Nothing in this window can type: it only tells lzrprf what you did.
//
// lzrprf talks to it one line at a time, on its standard input and output.
//   From lzrprf:  F <wide> <high>    a new frame of this size begins
//                 R... and X...      its lines
//                 E                  the frame is whole: draw it
//                 T <title>          the window's title
//                 C <text as encodeURIComponent writes it>  your copy, built by lzrprf: put on the clipboard
//   To lzrprf:    key <name>[ shift], ctrl <c>, text <text>    a key
//                 action <name>      a shortcut of the terminal, by the name of its action, never its key
//                 paste <text as encodeURIComponent writes it>  a paste
//                 copy               Copy: lzrprf answers with C
//                 click <x> <y>      a press, in points from the top left
//                 drag <x> <y>, release <x> <y>        a press moved, and let go
//                 wheel <x> <y> <lines>                a turn of the wheel there: up as -<lines>
//                 size <wide> <high> the window's new size
//
// Started as "osascript -l JavaScript terminal.js window", in a sandbox of its own. Started with "check" instead, it
// opens no window and needs no screen: it draws each frame into an image in memory, answers "P <x> <y>" with that
// point's colour and opacity, turns "K <flags> <keyCode> <characters> <bare characters>" into the line the window would say, and
// says "refused <line>" for any line of another form. lzrprf's tests use it so (src/window_tests.rs).
ObjC.import('Cocoa');
ObjC.import('CoreGraphics');

var SHIFT = 1 << 17, CONTROL = 1 << 18, OPTION = 1 << 19, COMMAND = 1 << 20;
// The keys with a name: as src/keys.rs names them.
var NAMED = { 36: 'Enter', 76: 'Enter', 48: 'Tab', 51: 'Backspace', 53: 'Escape', 117: 'Delete', 116: 'PageUp', 121: 'PageDown',
    126: 'ArrowUp', 125: 'ArrowDown', 124: 'ArrowRight', 123: 'ArrowLeft', 115: 'Home', 119: 'End', 49: 'Space' };
// Never typed: controls, format characters, surrogates, non-characters (src/keys.rs UNSHOWN, its part that is text).
var UNSHOWN = /[\u{0000}-\u{001f}\u{007f}-\u{009f}\u{00ad}\u{0600}-\u{0605}\u{061c}\u{06dd}\u{070f}\u{08e2}\u{180e}\u{200b}-\u{200f}\u{2028}-\u{202e}\u{2060}-\u{2064}\u{2066}-\u{206f}\u{d800}-\u{dfff}\u{e000}-\u{f8ff}\u{fdd0}-\u{fdef}\u{feff}\u{fff9}-\u{fffb}\u{fffe}\u{ffff}]/gu;    // u: an emoji is one character, never two halves
var TEXT_MOST = 1024;    // the most bytes of one text line; a longer typing goes in several

var to = $.NSFileHandle.fileHandleWithStandardOutput, from = $.NSFileHandle.fileHandleWithStandardInput;
// LOG-SEVERITY-EXEMPT(say writes the window's lines to lzrprf on standard output, read as words of the protocol; it logs nothing)
function say(line) { to.writeData($(line + '\n').dataUsingEncoding(4)); }
// What went wrong, on standard error: a stamp, how bad, and what failed. lzrprf keeps it with its own log.
function log(level, what, fault) {
    $.NSFileHandle.fileHandleWithStandardError.writeData($(new Date().toISOString() + ' ' + level + ' [lzrprf window] ' + what + ': ' + fault + '\n').dataUsingEncoding(4));
}
// The whole lines among the bytes read so far. A line or a character may come in two reads: the bytes after the last
// line end are held for the next, and only whole lines are read as UTF-8, so neither is broken.
var held = $.NSMutableData.data, NEWLINE = $('\n').dataUsingEncoding(4);
function linesOf(data) {
    held.appendData(data);
    var end = held.rangeOfDataOptionsRange(NEWLINE, 1, $.NSMakeRange(0, +held.length));    // 1: from the end
    if (end.length == 0) return [];
    var upto = +end.location, whole = held.subdataWithRange($.NSMakeRange(0, upto));
    held = $.NSMutableData.dataWithData(held.subdataWithRange($.NSMakeRange(upto + 1, +held.length - upto - 1)));
    var text = $.NSString.alloc.initWithDataEncoding(whole, 4);
    if (text.isNil()) { log('WARN', 'lines that are no UTF-8 were passed over', upto + ' bytes'); return []; }
    return text.js.split('\n').filter(function (line) { return line; });
}

// The line a key you pressed is said as, or '' for a key that types nothing (Command is the window's own).
function keyLine(flags, code, chars, bare) {
    if (flags & COMMAND) return '';
    if (flags & CONTROL) {
        var c = String(bare || '').toLowerCase();
        if (c == ' ') c = '@';
        return /^[a-z@\[\\\]^_]$/.test(c) ? 'ctrl ' + c : '';
    }
    var shift = flags & SHIFT ? ' shift' : '';
    if (NAMED[code]) return 'key ' + NAMED[code] + shift;
    if (/^[\x21-\x7e]$/.test(chars)) return 'key ' + chars + shift;
    var text = String(chars || '').replace(UNSHOWN, '');
    return text ? 'text ' + text : '';
}
// The terminal's shortcuts: a key of these is said as the name of its action, never as the key. None is a key of the
// window's menus. Modifiers in the order c Command, t Control, o Option, s Shift; the key by its name or its character.
var SHORTCUTS = { 'c \\': 'split-right', 'cs d': 'split-down', 'cs w': 'close-pane', 'cs left': 'focus-left', 'cs right': 'focus-right',
    'cs up': 'focus-up', 'cs down': 'focus-down', 'ct left': 'size-left', 'ct right': 'size-right', 'ct up': 'size-up', 'ct down': 'size-down',
    'ct =': 'equalise', 'ts t': 'tab-new', 'ts w': 'tab-close', 't pagedown': 'tab-next', 't pageup': 'tab-prev', 'ts pagedown': 'tab-right',
    'ts pageup': 'tab-left', 'c s': 'save' };
var SHORTCUT_KEYS = { 123: 'left', 124: 'right', 125: 'down', 126: 'up', 116: 'pageup', 121: 'pagedown' };
function shortcut(flags, code, bare) {
    var mods = (flags & COMMAND ? 'c' : '') + (flags & CONTROL ? 't' : '') + (flags & OPTION ? 'o' : '') + (flags & SHIFT ? 's' : '');
    var name = SHORTCUTS[mods + ' ' + (SHORTCUT_KEYS[code] || String(bare || '').toLowerCase())];
    return name ? 'action ' + name : '';
}
// What a key is said as: the action of a shortcut, or the lines of a key.
function keyLines(flags, code, chars, bare) {
    var action = shortcut(flags, code, bare);
    return action ? [action] : textLines(keyLine(flags, code, chars, bare));
}
// Typed text in lines of at most TEXT_MOST bytes, split between characters.
function textLines(line) {
    if (line.indexOf('text ') != 0) return line ? [line] : [];
    var all = [], text = '', bytes = 0;
    Array.from(line.slice(5)).forEach(function (one) {
        var size = encodeURIComponent(one).replace(/%[0-9A-F]{2}/g, 'x').length;
        if (bytes + size > TEXT_MOST) { all.push('text ' + text); text = ''; bytes = 0; }
        text += one; bytes += size;
    });
    if (text) all.push('text ' + text);
    return all;
}

// A frame: its size and what draws it, made from its lines. A line lzrprf would not have sent is refused, never drawn.
var inks = {}, faces = {};
function colour(hex) {
    if (!inks[hex]) inks[hex] = $.NSColor.colorWithSRGBRedGreenBlueAlpha(parseInt(hex.slice(0, 2), 16) / 255, parseInt(hex.slice(2, 4), 16) / 255,
        parseInt(hex.slice(4, 6), 16) / 255, hex.length > 6 ? parseInt(hex.slice(6, 8), 16) / 255 : 1);
    return inks[hex];
}
function face(flags, size, hex) {    // flags: 1 bold, 2 italic, 4 fixed width, 8 underlined
    var key = flags + ' ' + size + ' ' + hex;
    if (!faces[key]) {
        var name = flags & 4 ? (flags & 1 ? (flags & 2 ? 'Menlo-BoldItalic' : 'Menlo-Bold') : flags & 2 ? 'Menlo-Italic' : 'Menlo-Regular')
            : (flags & 1 ? (flags & 2 ? 'Arial-BoldItalicMT' : 'Arial-BoldMT') : flags & 2 ? 'Arial-ItalicMT' : 'ArialMT');
        var how = $.NSMutableDictionary.alloc.init, one = $.NSFont.fontWithNameSize($(name), size);
        if (one.isNil()) one = $.NSFont.systemFontOfSize(size);
        how.setObjectForKey(one, $.NSFontAttributeName);
        how.setObjectForKey(colour(hex), $.NSForegroundColorAttributeName);
        if (flags & 8) how.setObjectForKey($.NSNumber.numberWithInt(1), $.NSUnderlineStyleAttributeName);
        faces[key] = [how, one.ascender];
    }
    return faces[key];
}
var RECT = /^R(0|[1-9]\d{0,5}),(0|[1-9]\d{0,5}),([1-9]\d{0,5}),([1-9]\d{0,5}),([0-9a-f]{8})$/;
var RUN = /^X(0|[1-9]\d{0,5})u,(0|[1-9]\d{0,5}),([1-9]\d?),([@A-O]),([0-9a-f]{6})(?:~([1-9]\d{0,5}))?,([\s\S]+)$/;
function framed(wide, high) { return { wide: wide, high: high, ops: [] }; }
function lineTaken(frame, line) {
    var r = RECT.exec(line), x = RUN.exec(line);
    if (r) { frame.ops.push(['R', +r[1], +r[2], +r[3], +r[4], colour(r[5])]); return true; }
    if (x) {
        var flags = x[4].charCodeAt(0) - 64, size = +x[3], look = face(flags, size, x[5]), text = x[7], span = x[6] ? +x[6] : 0;
        var kern = 0, chars = Array.from(text);
        if (span && chars.length >= 2) kern = (span - $(chars.slice(0, -1).join('')).sizeWithAttributes(look[0]).width) / (chars.length - 1);
        var how = look[0];
        if (kern) { how = $.NSMutableDictionary.dictionaryWithDictionary(look[0]); how.setObjectForKey($.NSNumber.numberWithDouble(kern), $.NSKernAttributeName); }
        frame.ops.push(['X', +x[1] / 64, +x[2] - look[1], $(text), how]);    // drawn from the top: the baseline is the ascent below it
        return true;
    }
    return false;
}
// Draws a frame where the current graphics context is, flipped: y grows downwards.
function drawn(frame) {
    $.NSColor.blackColor.setFill;
    $.NSRectFill($.NSMakeRect(0, 0, frame.wide, frame.high));
    frame.ops.forEach(function (op) {
        if (op[0] == 'R') { op[5].setFill; $.NSRectFillUsingOperation($.NSMakeRect(op[1], op[2], op[3], op[4]), $.NSCompositingOperationSourceOver); }
        else op[3].drawAtPointWithAttributes($.NSMakePoint(op[1], op[2]), op[4]);
    });
}

// The window: a view that draws the frame shown, and tells lzrprf each key, paste and press. Nothing else is said.
var shown = framed(0, 0), coming = null, view = null, win = null;
function heard(line) {
    var f = /^F ([1-9]\d{0,4}) ([1-9]\d{0,4})$/.exec(line);
    if (f) { coming = framed(+f[1], +f[2]); return; }
    if (line == 'E' && coming) { shown = coming; coming = null; if (view) view.needsDisplay = true; return; }
    if (line.indexOf('T ') == 0) { if (win) win.title = $(line.slice(2, 82)); return; }
    var copied = /^C (\S+)$/.exec(line);
    if (copied) { clipped(decodeURIComponent(copied[1])); return; }
    if (coming && lineTaken(coming, line)) return;
    return 'refused';
}
var WHEEL_MOST = 100;    // the most lines of one turn of the wheel lzrprf takes (src/terminal.rs WHEEL)
// A press's point in the view, said with its word when it is inside the frame shown; a point outside is never said.
function pointSaid(word, event, rest) {
    var at = view.convertPointFromView(event.locationInWindow, $()), x = Math.round(at.x), y = Math.round(at.y);
    if (x >= 0 && y >= 0 && x < shown.wide && y < shown.high) say(word + x + ' ' + y + rest);
}
// lzrprf's copied text, put on the clipboard: only lzrprf's "C" line puts anything there.
function clipped(text) {
    var board = $.NSPasteboard.generalPasteboard;
    board.clearContents;
    board.setStringForType($(text), $.NSPasteboardTypeString);
}
function windowRun() {
    var app = $.NSApplication.sharedApplication;
    app.setActivationPolicy($.NSApplicationActivationPolicyRegular);
    ObjC.registerSubclass({ name: 'LzrprfTerminalView', superclass: 'NSView', methods: {
        'isFlipped': { types: ['bool', []], implementation: function () { return true; } },
        'acceptsFirstResponder': { types: ['bool', []], implementation: function () { return true; } },
        'drawRect:': { types: ['void', ['id']], implementation: function (rect) { try { drawn(shown); } catch (fault) { log('ERROR', 'a frame was not drawn', fault); } } },
        'keyDown:': { types: ['void', ['id']], implementation: function (event) {
            keyLines(+event.modifierFlags, +event.keyCode, event.characters.js, event.charactersIgnoringModifiers.js).forEach(say);
        } },
        // A key with Command reaches the view before the window's menus: only the terminal's shortcuts are taken here.
        'performKeyEquivalent:': { types: ['bool', ['id']], implementation: function (event) {
            if (+event.type != 10) return false;    // 10: a key pressed
            var action = shortcut(+event.modifierFlags, +event.keyCode, event.charactersIgnoringModifiers.js);
            if (action) say(action);
            return !!action;
        } },
        'mouseDown:': { types: ['void', ['id']], implementation: function (event) {
            var at = view.convertPointFromView(event.locationInWindow, $()), x = Math.round(at.x), y = Math.round(at.y);
            if (x >= 0 && y >= 0 && x < shown.wide && y < shown.high) say('click ' + x + ' ' + y);
        } },
        'mouseDragged:': { types: ['void', ['id']], implementation: function (event) { pointSaid('drag ', event, ''); } },
        'mouseUp:': { types: ['void', ['id']], implementation: function (event) { pointSaid('release ', event, ''); } },
        // A turn of the wheel: its lines, up as "-": at most WHEEL_MOST, and none for a turn of less than a line.
        'scrollWheel:': { types: ['void', ['id']], implementation: function (event) {
            var lines = Math.min(WHEEL_MOST, Math.round(Math.abs(+event.scrollingDeltaY) / (event.hasPreciseScrollingDeltas ? 16 : 1)));
            if (lines > 0) pointSaid('wheel ', event, ' ' + (+event.scrollingDeltaY > 0 ? '-' : '') + lines);
        } },
        // Copy asks lzrprf: it builds the text from what it drew inside your selection, and the window is told it.
        'copy:': { types: ['void', ['id']], implementation: function (sender) { say('copy'); } },
        'paste:': { types: ['void', ['id']], implementation: function (sender) {
            var text = $.NSPasteboard.generalPasteboard.stringForType($.NSPasteboardTypeString);
            if (!text.isNil() && text.js) say('paste ' + encodeURIComponent(text.js.replace(UNSHOWN, function (c) { return /[\t\r\n]/.test(c) ? c : ''; })));
        } },
        'setFrameSize:': { types: ['void', ['{CGSize=dd}']], implementation: function (size) {
            ObjC.super(this).setFrameSize(size);
            say('size ' + Math.round(size.width) + ' ' + Math.round(size.height));
        } }
    } });
    ObjC.registerSubclass({ name: 'LzrprfTerminalHand', methods: {
        'heard:': { types: ['void', ['id']], implementation: function (note) {
            var data = from.availableData;
            if (data.length == 0) { app.terminate($()); return; }    // lzrprf is gone: so is its window
            linesOf(data).forEach(function (line) { try { heard(line); } catch (fault) { log('ERROR', 'a line was not taken', fault); } });
            from.waitForDataInBackgroundAndNotify;
        } },
        'applicationShouldTerminateAfterLastWindowClosed:': { types: ['bool', ['id']], implementation: function (sender) { return true; } }
    } });
    var hand = $.LzrprfTerminalHand.alloc.init;
    app.delegate = hand;
    win = $.NSWindow.alloc.initWithContentRectStyleMaskBackingDefer($.NSMakeRect(0, 0, 800, 500), 15, $.NSBackingStoreBuffered, false);
    view = $.LzrprfTerminalView.alloc.initWithFrame($.NSMakeRect(0, 0, 800, 500));
    win.contentView = view; win.title = $('Terminal'); win.center; win.makeFirstResponder(view);
    $.NSNotificationCenter.defaultCenter.addObserverSelectorNameObject(hand, 'heard:', $.NSFileHandleDataAvailableNotification, from);
    from.waitForDataInBackgroundAndNotify;
    win.makeKeyAndOrderFront($());
    app.activateIgnoringOtherApps(true);
    app.run;
}

// Check: no window, no screen. Each frame is drawn into an image in memory, and only what was asked is said.
function checkRun() {
    var image = null, data;
    while ((data = from.availableData).length > 0) linesOf(data).forEach(function (line) {    // read as the window reads
        var p = /^P (\d+) (\d+)$/.exec(line), k = /^K (\d+) (\d+) (\S*) (\S*)$/.exec(line);
        if (p) {
            var scale = image ? image.pixelsWide / image.size.width : 1;    // an image in memory may hold two pixels a point
            var c = image ? image.colorAtXY(Math.floor(+p[1] * scale), Math.floor(+p[2] * scale)) : null;
            var hex = c && !c.isNil() ? [c.redComponent, c.greenComponent, c.blueComponent, c.alphaComponent].map(function (v) { return ('0' + Math.round(v * 255).toString(16)).slice(-2); }).join('') : 'none';
            return say('P ' + p[1] + ' ' + p[2] + ' ' + hex);
        }
        var copied = /^C (\S+)$/.exec(line);
        if (copied) return say('copied ' + JSON.stringify(decodeURIComponent(copied[1])));    // the clipboard is not touched
        if (k) return say('K ' + JSON.stringify(keyLines(+k[1], +k[2], decodeURIComponent(k[3]), decodeURIComponent(k[4]))));
        if (line == 'E' && coming) {
            var cg = $.CGBitmapContextCreate($(), coming.wide, coming.high, 8, 0, $.CGColorSpaceCreateWithName($.kCGColorSpaceSRGB), 1);    // 1: alpha last, premultiplied
            $.CGContextTranslateCTM(cg, 0, coming.high); $.CGContextScaleCTM(cg, 1, -1);    // y grows downwards, as in the window's view
            $.NSGraphicsContext.saveGraphicsState;
            $.NSGraphicsContext.setCurrentContext($.NSGraphicsContext.graphicsContextWithCGContextFlipped(cg, true));
            drawn(coming);
            $.NSGraphicsContext.restoreGraphicsState;
            image = $.NSBitmapImageRep.alloc.initWithCGImage($.CGBitmapContextCreateImage(cg));    // an image in memory, in sRGB whatever the screens are
            say('drew ' + coming.ops.filter(function (op) { return op[0] == 'R'; }).length + ' ' + coming.ops.filter(function (op) { return op[0] == 'X'; }).length);
            coming = null;
            return;
        }
        if (heard(line) == 'refused') say('refused ' + line);
    });
}

function run(argv) {
    if (argv[0] == 'check') return checkRun();
    if (argv[0] == 'window') return windowRun();
}
