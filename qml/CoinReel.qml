// The coin in the header's pill. A tap unfolds the panel; dragging it up or
// down (or the wheel) goes through the favourites like a reel, and the chart
// changes when it stops, not at each one that passes.
import QtQuick
import HyperV

Item {
    id: reel
    required property var win
    readonly property bool held: tap.pressed
    signal tapped()
    signal scrolled()

    property var ring: [win.symbol]          // the favourites, and the one shown if it is not among them
    property real pos: 0                     // which one is in the middle; between two while it moves
    readonly property int now: Math.round(pos)
    property bool moving: false
    property real wide: 80
    function at(i) { const n = ring.length; return ring[((i % n) + n) % n] }
    function settle() {
        if (moving) return
        ring = win.saved.indexOf(win.symbol) >= 0 ? win.saved : [win.symbol].concat(win.saved)
        pos = ring.indexOf(win.symbol)
    }
    function step(d) { if (ring.length < 2) return; moving = true; scrolled(); snap.stop(); snap.to = Math.round(snap.goal(pos)) + d; snap.start() }
    function finish() { const s = at(now); moving = false; if (s !== win.symbol) win.openSymbol(s); else settle() }
    Component.onCompleted: settle()
    Connections { target: reel.win; function onSymbolChanged() { reel.settle() } function onSavedChanged() { reel.settle() } }

    width: wide + 64
    Behavior on width { enabled: reel.moving; NumberAnimation { duration: 140; easing.type: Easing.OutCubic } }
    clip: true

    Repeater {
        model: [-1, 0, 1]
        Item {
            id: one
            required property int modelData
            readonly property string symbol: reel.at(reel.now + modelData)
            readonly property var about: JSON.parse(Hub.describe(symbol))
            readonly property real off: reel.now + modelData - reel.pos
            readonly property real wide: Math.min(136, Math.max(pair.implicitWidth, venue.implicitWidth))
            onWideChanged: if (modelData === 0) reel.wide = wide
            Component.onCompleted: if (modelData === 0) reel.wide = wide
            width: reel.width; height: reel.height; y: off * height
            visible: Math.abs(off) < 1; opacity: 1 - Math.abs(off) * 0.9
            Coin { id: logo; x: 9; anchors.verticalCenter: parent.verticalCenter; base: one.about[0] }
            Column {
                anchors { left: logo.right; leftMargin: 9; verticalCenter: parent.verticalCenter }
                width: one.wide
                T { id: pair; width: parent.width; elide: Text.ElideRight; text: one.about[0] + (one.about[1] ? "/" + one.about[1] : ""); font.pixelSize: 16; font.bold: true }
                T { id: venue; width: parent.width; elide: Text.ElideRight; text: one.about[2].replace("Perpetuo", "Perp"); font.pixelSize: 11; color: Theme.fgDim }
            }
        }
    }
    NumberAnimation {
        id: snap
        function goal(p) { return reel.moving && to !== undefined && Math.abs(to - p) < 6 && wheeling.running ? to : p }
        target: reel; property: "pos"; duration: 170; easing.type: Easing.OutCubic
        onFinished: if (!wheeling.running) reel.finish()
    }
    Timer { id: wheeling; interval: 350; onTriggered: if (!snap.running && !tap.pressed) reel.finish() }
    WheelHandler {
        property real sum: 0
        onWheel: e => { sum += e.angleDelta.y; const n = Math.trunc(sum / 120); if (n !== 0) { sum -= n * 120; reel.step(-n); wheeling.restart() } }
    }
    MouseArea {
        id: tap
        readonly property real each: 40      // px of finger for each coin
        property real y0; property real p0; property bool dragged
        anchors.fill: parent
        preventStealing: true
        onPressed: e => { snap.stop(); wheeling.stop(); y0 = e.y; p0 = reel.pos; dragged = false }
        onPositionChanged: e => {
            if (!dragged && Math.abs(e.y - y0) > 10 && reel.ring.length > 1) { dragged = true; reel.moving = true; y0 = e.y; reel.scrolled() }
            if (dragged) reel.pos = p0 - (e.y - y0) / each
        }
        onReleased: if (reel.moving) { snap.to = reel.now; snap.restart() }
        onCanceled: if (reel.moving) { snap.to = reel.now; snap.restart() }
        onClicked: if (!dragged && !reel.moving) reel.tapped()
    }
}
