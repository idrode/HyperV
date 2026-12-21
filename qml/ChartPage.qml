// The chart: header, bar sizes, the drawing (Chart, Rust) with its texts,
// and the fingers: one moves, two zoom, a long press shows the crosshair,
// the price column stretches the prices (double tap: automatic again).
import QtQuick
import HyperV

Item {
    id: page
    required property var win
    property alias chart: chart
    readonly property bool wide: width > height
    readonly property var about: JSON.parse(Hub.describe(win.symbol))
    readonly property var price: win.prices[win.symbol]
    readonly property var sc: JSON.parse(chart.scene)
    readonly property bool starred: win.saved.indexOf(win.symbol) >= 0
    readonly property real headH: wide ? 52 : 116

    // ── Header ──────────────────────────────────────────────────────────
    Item {
        id: top
        width: parent.width; height: 60
        Rectangle {
            x: 8; y: 4; width: name.width + 24; height: page.wide ? 44 : 52; radius: 18
            color: nameTap.pressed ? Theme.high : "transparent"
            Row {
                id: name
                x: 8; height: parent.height; spacing: 10
                Coin { anchors.verticalCenter: parent.verticalCenter; base: page.about[0] }
                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    T { text: page.about[0] + (page.about[1] ? "/" + page.about[1] : ""); font.pixelSize: 17; font.bold: true }
                    T { text: page.about[2]; font.pixelSize: 11; color: Theme.fgDim }
                }
                Sym { height: parent.height; text: "expand_more"; color: Theme.fgDim }
            }
            MouseArea { id: nameTap; anchors.fill: parent; onClicked: page.win.showList() }
        }
        Row {
            anchors { right: parent.right; rightMargin: 8 }
            y: 4; height: page.wide ? 44 : 52
            Column {
                anchors.verticalCenter: parent.verticalCenter
                visible: !!page.price
                T { anchors.right: parent.right; text: page.price ? page.price.last : ""; font.pixelSize: page.wide ? 16 : 19; font.bold: true }
                T { anchors.right: parent.right; text: page.price ? page.price.pct : ""; font.pixelSize: 12; color: page.price && page.price.up ? Theme.up : Theme.down }
            }
            Sym { width: 48; height: parent.height; text: "star"; filled: page.starred; color: page.starred ? Theme.up : Theme.fgDim
                MouseArea { anchors.fill: parent; onClicked: Hub.toggle(page.win.symbol) } }
        }
    }
    Row {
        id: sizes
        readonly property real each: page.wide ? 46 : (page.width - 16 - 7 * 4) / 8
        x: page.wide ? (page.width - width) / 2 : 8; y: page.wide ? 6 : 66
        spacing: 4
        Repeater {
            model: ["1m", "5m", "15m", "1h", "4h", "1d", "1w"]
            delegate: Rectangle {
                id: pill
                required property string modelData
                readonly property bool on: modelData === page.win.tf
                width: sizes.each; height: 40; radius: 20
                color: on ? Theme.up : tapTf.pressed ? Theme.highest : Theme.card
                T { anchors.centerIn: parent; text: pill.modelData; font.pixelSize: 14; font.bold: pill.on; color: pill.on ? "#000000" : Theme.fgDim }
                MouseArea { id: tapTf; anchors.fill: parent; onClicked: page.win.setTf(pill.modelData) }
            }
        }
        Rectangle {
            width: sizes.each; height: 40; radius: 20
            color: tapInd.pressed ? Theme.highest : Theme.card
            Sym { anchors.centerIn: parent; text: "tune"; font.pixelSize: 21 }
            MouseArea { id: tapInd; anchors.fill: parent; onClicked: sheet.open = true }
        }
    }

    // ── Drawing ─────────────────────────────────────────────────────────
    Item {
        id: area
        anchors { fill: parent; topMargin: page.headH }
        clip: true

        Chart { id: chart; anchors.fill: parent }

        readonly property real plot: width - chart.axisWidth
        // a fixed set of texts: moving the chart makes none new
        Repeater {
            model: 28
            delegate: T {
                required property int index
                readonly property var d: page.sc.prices ? page.sc.prices[index] : undefined
                visible: d !== undefined
                x: area.plot + 6; y: d ? d[0] - height / 2 : 0
                text: d ? d[1] : ""; font.pixelSize: 11; color: Theme.fgDim
            }
        }
        Repeater {
            model: 14
            delegate: T {
                required property int index
                readonly property var d: page.sc.times ? page.sc.times[index] : undefined
                visible: d !== undefined
                x: d ? d[0] - width / 2 : 0; y: page.sc.timeTop !== undefined ? page.sc.timeTop : 0; height: 26
                text: d ? d[1] : ""; font.pixelSize: 11; color: Theme.fgDim
            }
        }
        Rectangle {
            readonly property var l: page.sc.last
            visible: !!l
            x: area.plot; y: l ? l.y - height / 2 : 0; width: chart.axisWidth; height: 32; radius: 6
            color: l && l.up ? Theme.up : Theme.down
            Column {
                anchors.centerIn: parent
                T { anchors.horizontalCenter: parent.horizontalCenter; text: parent.parent.l ? parent.parent.l.price : ""; font.pixelSize: 11; font.bold: true; color: "#000000" }
                T { anchors.horizontalCenter: parent.horizontalCenter; text: parent.parent.l ? parent.parent.l.count : ""; font.pixelSize: 9; color: "#000000" }
            }
        }
        // crosshair labels
        Rectangle {
            readonly property var c: page.sc.cross
            visible: !!c
            x: area.plot; y: c ? Math.max(0, c.y - height / 2) : 0; width: chart.axisWidth; height: 22; radius: 6; color: Theme.fg
            T { anchors.centerIn: parent; text: parent.c ? parent.c.price : ""; font.pixelSize: 11; font.bold: true; color: "#000000" }
        }
        Rectangle {
            readonly property var c: page.sc.cross
            visible: !!c
            width: when.implicitWidth + 16; height: 22; radius: 6; color: Theme.fg
            x: c ? Math.max(0, Math.min(area.plot - width, c.x - width / 2)) : 0; y: page.sc.timeTop ? page.sc.timeTop + 2 : 0
            T { id: when; anchors.centerIn: parent; text: parent.c ? parent.c.time : ""; font.pixelSize: 11; font.bold: true; color: "#000000" }
        }
        // alerts: a bell on their lines, and a button to make one at the crosshair
        Repeater {
            model: page.sc.marks ? page.sc.marks.length : 0
            Sym { required property int index; x: area.plot - 20; y: (page.sc.marks && page.sc.marks[index] || 0) - 18; text: "notifications"; filled: true; font.pixelSize: 15; color: "#ffd166" }
        }
        // legend
        Rectangle { visible: page.win.shown.foot === true && legend.visible; x: 4; y: 2; width: legend.width + 12; height: legend.height + 8; radius: 8; color: "#b0000000" }
        Column {
            id: legend
            x: 10; y: 6; spacing: 2
            visible: !!page.sc.bar
            Row {
                spacing: 8
                Repeater {
                    model: [["A", "o"], ["Mx", "h"], ["Mn", "l"], ["C", "c"]]
                    delegate: Row {
                        id: leg
                        required property var modelData
                        spacing: 3
                        T { text: leg.modelData[0]; font.pixelSize: 10; color: Theme.fgDim }
                        T { text: page.sc.bar ? page.sc.bar[leg.modelData[1]] : ""; font.pixelSize: 10; color: page.sc.bar && page.sc.bar.up ? Theme.up : Theme.down }
                    }
                }
                T { text: page.sc.bar ? page.sc.bar.chg : ""; font.pixelSize: 10; color: page.sc.bar && page.sc.bar.up ? Theme.up : Theme.down }
            }
            T { visible: page.win.shown.volume === true; text: "Vol " + (page.sc.bar ? page.sc.bar.v : ""); font.pixelSize: 10; color: Theme.fgDim }
            T { visible: typeof page.sc.liq === "string"; text: "Liquidaciones " + (page.sc.liq || ""); font.pixelSize: 10; color: "#ff5ad8" }
            T { visible: typeof page.sc.foot === "string"; text: "Footprint: " + (page.sc.foot || ""); font.pixelSize: 10; color: Theme.accent }
        }
        Repeater {                                   // the names of the panes below
            model: 3
            T {
                required property int index
                readonly property var d: page.sc.panes ? page.sc.panes[index] : undefined
                visible: d !== undefined
                x: 10; y: d ? d[0] : 0; text: d ? d[1] : ""; font.pixelSize: 10; color: d ? d[2] : Theme.fg
            }
        }
        T {
            anchors.centerIn: parent; width: parent.width - 60; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
            text: chart.error !== "" ? chart.error : chart.loading ? "Cargando…" : ""; color: Theme.fgDim
        }

        // ── Fingers ─────────────────────────────────────────────────────
        MultiPointTouchArea {
            id: touch
            anchors.fill: parent
            maximumTouchPoints: 2
            property string mode: ""       // "", wait, pan, axis, cross, pinch
            property real px; property real py; property real sx; property real sy
            property real spread; property bool tall
            property real vx: 0; property real lastT: 0; property real tapT: 0
            touchPoints: [TouchPoint { id: a }, TouchPoint { id: b }]

            function begin(p) { px = sx = p.x; py = sy = p.y; vx = 0; lastT = Date.now() }
            onPressed: {
                throwing.stop()
                if (a.pressed && b.pressed) {
                    hold.stop()
                    mode = "pinch"
                    tall = Math.abs(a.y - b.y) > 2 * Math.abs(a.x - b.x)
                    spread = Math.max(30, tall ? Math.abs(a.y - b.y) : Math.abs(a.x - b.x))
                    px = (a.x + b.x) / 2; py = (a.y + b.y) / 2
                } else {
                    const p = a.pressed ? a : b
                    begin(p)
                    mode = p.x > area.plot ? "axis" : chart.crosshair ? "cross" : "wait"
                    if (mode === "wait") hold.restart()
                }
            }
            onUpdated: {
                if (mode === "pinch") {
                    if (!a.pressed || !b.pressed) return
                    const s = Math.max(30, tall ? Math.abs(a.y - b.y) : Math.abs(a.x - b.x))
                    const cx = (a.x + b.x) / 2, cy = (a.y + b.y) / 2
                    if (tall) chart.zoomPrice(s / spread); else chart.zoom(s / spread, cx)
                    chart.pan(cx - px, cy - py)
                    spread = s; px = cx; py = cy
                    return
                }
                const p = a.pressed ? a : b
                if (mode === "wait" && Math.hypot(p.x - sx, p.y - sy) > 8) { hold.stop(); mode = "pan"; px = p.x; py = p.y; lastT = Date.now() }
                if (mode === "pan") {
                    const now = Date.now(), dt = now - lastT
                    chart.pan(p.x - px, p.y - py)
                    if (dt > 0) { vx = 0.6 * vx + 0.4 * (p.x - px) / dt; lastT = now }
                } else if (mode === "axis") {
                    if (p.y !== py) chart.zoomPrice(Math.exp((py - p.y) / 180))
                } else if (mode === "cross") chart.cross(p.x, p.y - 40)   // above the finger, to see it
                px = p.x; py = p.y
            }
            onReleased: {
                hold.stop()
                if (a.pressed || b.pressed) {      // one of two is still down: go on moving with it
                    begin(a.pressed ? a : b); mode = "pan"; return
                }
                const now = Date.now(), still = Math.hypot(px - sx, py - sy) < 8
                if (mode === "pan" && Math.abs(vx) > 0.15 && now - lastT < 60) { throwing.v = vx; throwing.restart() }
                else if (mode === "axis" && still) { if (now - tapT < 350) chart.autoPrice(); tapT = now }
                else if (mode === "cross" && still && !hold.fired) chart.clearCross()
                hold.fired = false
                mode = ""
            }
            onCanceled: { hold.stop(); hold.fired = false; mode = "" }
            Timer {
                id: hold
                property bool fired: false
                interval: 320
                onTriggered: { fired = true; touch.mode = "cross"; chart.cross(touch.px, touch.py - 40) }
            }
            FrameAnimation {
                id: throwing
                property real v: 0         // px per ms
                onTriggered: {
                    const dt = Math.min(50, frameTime * 1000)
                    const on = chart.pan(v * dt, 0)
                    v *= Math.exp(-dt / 325)
                    if (!on || Math.abs(v) < 0.02) stop()
                }
            }
        }
        Btn {
            readonly property var c: page.sc.cross
            visible: !!c && !!c.raw && touch.mode === ""
            x: (area.plot - width) / 2; y: (page.sc.ph || 0) - 60; icon: "notification_add"; text: "Avisar en " + (c ? c.price : "")
            onClicked: { const e = Hub.alert("add", JSON.stringify({ symbol: page.win.symbol, price: c.raw })); page.win.toast(e || "Aviso puesto"); chart.clearCross(); page.win.alertsChanged() }
        }
        WheelHandler { onWheel: e => chart.zoom(Math.exp(e.angleDelta.y / 800), e.x) }

        Rectangle {
            visible: page.sc.away === true || chart.manual
            anchors { right: parent.right; rightMargin: chart.axisWidth + 12 }
            y: (page.sc.ph || 0) - 60; width: 44; height: 44; radius: 22
            color: tapLive.pressed ? Theme.highest : Theme.high
            Sym { anchors.centerIn: parent; text: "last_page"; color: Theme.up }
            MouseArea { id: tapLive; anchors.fill: parent; onClicked: chart.goLive() }
        }
    }

    IndicatorSheet { id: sheet; anchors.fill: parent; win: page.win }
    property alias sheetOpen: sheet.open
}
