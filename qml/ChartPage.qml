// The chart: header, its menus (bar size, drawing tools), the drawing (Chart, Rust) with its texts,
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
    readonly property real headH: wide ? 52 : 64

    // ── Header: the coin and the bar size in one pill, the pencil in the next ──
    readonly property real pillH: wide ? 44 : 52
    readonly property real pillY: wide ? 4 : 6
    property string menu: ""             // what is unfolded: "", "tf" or "draw"
    readonly property var tools: [["trend", "Tendencia", "trending_up"], ["ray", "Rayo", "arrow_outward"], ["line", "Recta", "open_in_full"], ["hline", "Horizontal", "horizontal_rule"],
        ["vline", "Vertical", "horizontal_rule"], ["rect", "Rectángulo", "rectangle"], ["fib", "Fibonacci", "table_rows"]]

    Rectangle {
        id: coinPill
        x: 8; y: page.pillY; width: name.width + tfPart.width; height: page.pillH; radius: height / 2
        color: Theme.card
        Rectangle { visible: nameTap.pressed; width: name.width; height: parent.height; radius: parent.radius; color: Theme.highest }
        Rectangle { visible: tfTap.pressed || page.menu === "tf"; x: tfPart.x; width: tfPart.width; height: parent.height; radius: parent.radius; color: Theme.highest }
        Item {
            id: name
            width: names.x + names.width + 12; height: parent.height
            Coin { id: logo; x: 9; anchors.verticalCenter: parent.verticalCenter; base: page.about[0] }
            Column {
                id: names
                anchors { left: logo.right; leftMargin: 9; verticalCenter: parent.verticalCenter }
                width: Math.min(148, Math.max(pair.implicitWidth, venue.implicitWidth))
                T { id: pair; width: parent.width; elide: Text.ElideRight; text: page.about[0] + (page.about[1] ? "/" + page.about[1] : ""); font.pixelSize: 16; font.bold: true }
                T { id: venue; width: parent.width; elide: Text.ElideRight; text: page.about[2].replace("Perpetuo", "Perp"); font.pixelSize: 11; color: Theme.fgDim }
            }
            MouseArea { id: nameTap; anchors.fill: parent; onClicked: { page.menu = ""; page.win.showList() } }
        }
        Item {
            id: tfPart
            anchors.left: name.right
            width: tfNow.implicitWidth + 50; height: parent.height
            Rectangle { width: 1; height: parent.height * 0.46; anchors.verticalCenter: parent.verticalCenter; color: Theme.fgDim; opacity: tfTap.pressed || nameTap.pressed || page.menu === "tf" ? 0 : 0.4 }
            T { id: tfNow; x: 14; height: parent.height; text: page.win.tf; font.pixelSize: 16; font.bold: true; color: Theme.up }
            Sym { x: tfNow.x + tfNow.width + 2; height: parent.height; text: "expand_more"; font.pixelSize: 22; color: Theme.fgDim; rotation: page.menu === "tf" ? 180 : 0; Behavior on rotation { NumberAnimation { duration: 160 } } }
            MouseArea { id: tfTap; anchors.fill: parent; onClicked: page.menu = page.menu === "tf" ? "" : "tf" }
        }
    }
    Rectangle {
        id: pencil
        readonly property bool lit: chart.tool !== "" || page.menu === "draw"
        anchors { left: coinPill.right; leftMargin: 6 }
        y: page.pillY; width: page.pillH; height: page.pillH; radius: height / 2
        color: lit ? Theme.up : tapPencil.pressed ? Theme.highest : Theme.card
        Sym { anchors.centerIn: parent; text: "edit"; font.pixelSize: 22; color: pencil.lit ? "#000000" : Theme.fg }
        // with a tool in hand, it puts it down
        MouseArea { id: tapPencil; anchors.fill: parent; onClicked: { if (chart.tool !== "") { chart.pickTool(""); page.menu = "" } else page.menu = page.menu === "draw" ? "" : "draw" } }
    }
    Rectangle {
        id: tune
        anchors { left: pencil.right; leftMargin: 6 }
        y: page.pillY; width: page.pillH; height: page.pillH; radius: height / 2
        color: tapInd.pressed ? Theme.highest : Theme.card
        Sym { anchors.centerIn: parent; text: "tune"; font.pixelSize: 22 }
        MouseArea { id: tapInd; anchors.fill: parent; onClicked: { page.menu = ""; sheet.open = true } }
    }
    Row {
        anchors { right: parent.right; rightMargin: 4 }
        y: page.pillY; height: page.pillH
        Column {
            anchors.verticalCenter: parent.verticalCenter
            visible: !!page.price
            T { anchors.right: parent.right; text: page.price ? page.price.last : ""; font.pixelSize: 16; font.bold: true }
            T { anchors.right: parent.right; text: page.price ? page.price.pct : ""; font.pixelSize: 12; color: page.price && page.price.up ? Theme.up : Theme.down }
        }
        Sym { width: 40; height: parent.height; text: "star"; filled: page.starred; color: page.starred ? Theme.up : Theme.fgDim
            MouseArea { anchors.fill: parent; onClicked: Hub.toggle(page.win.symbol) } }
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
            model: 48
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
            Repeater {
                model: page.sc.errs ? page.sc.errs.length : 0
                T { required property int index; text: "Script: " + page.sc.errs[index]; font.pixelSize: 10; color: Theme.down }
            }
            Repeater {
                model: page.sc.over ? page.sc.over.length : 0
                T { required property int index; text: page.sc.over[index][0]; font.pixelSize: 10; color: page.sc.over[index][1] }
            }
            T { visible: page.win.shown.volume === true; text: "Vol " + (page.sc.bar ? page.sc.bar.v : ""); font.pixelSize: 10; color: Theme.fgDim }
            T { visible: typeof page.sc.liq === "string"; text: "Liquidaciones " + (page.sc.liq || ""); font.pixelSize: 10; color: "#ff5ad8" }
            T { visible: typeof page.sc.foot === "string"; text: "Footprint: " + (page.sc.foot || ""); font.pixelSize: 10; color: Theme.accent }
        }
        Repeater {                                   // the names of the panes below
            model: 6
            T {
                required property int index
                readonly property var d: page.sc.panes ? page.sc.panes[index] : undefined
                visible: d !== undefined
                x: 10; y: d ? d[0] : 0; text: d ? d[1] : ""; font.pixelSize: 10; color: d ? d[2] : Theme.fg
            }
        }
        Repeater {                                   // texts of the drawings (Fibonacci levels)
            model: 16
            T {
                required property int index
                readonly property var d: page.sc.dtexts ? page.sc.dtexts[index] : undefined
                visible: d !== undefined
                x: d ? d[0] : 0; y: d ? d[1] : 0; text: d ? d[2] : ""; font.pixelSize: 10; color: d ? d[3] : Theme.fg
            }
        }
        Repeater {                                   // price of the horizontal lines, on the axis
            model: 10
            Rectangle {
                required property int index
                readonly property var d: page.sc.dlabels ? page.sc.dlabels[index] : undefined
                visible: d !== undefined
                x: area.plot; y: d ? d[0] - height / 2 : 0; width: chart.axisWidth; height: 20; radius: 6; color: d ? d[2] : "transparent"
                T { anchors.centerIn: parent; text: parent.d ? parent.d[1] : ""; font.pixelSize: 11; font.bold: true; color: "#000000" }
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
                    if (mode === "draw") chart.release()
                    mode = "pinch"
                    tall = Math.abs(a.y - b.y) > 2 * Math.abs(a.x - b.x)
                    spread = Math.max(30, tall ? Math.abs(a.y - b.y) : Math.abs(a.x - b.x))
                    px = (a.x + b.x) / 2; py = (a.y + b.y) / 2
                } else {
                    const p = a.pressed ? a : b
                    begin(p)
                    mode = chart.press(p.x, p.y) ? "draw" : p.x > area.plot ? "axis" : chart.crosshair ? "cross" : "wait"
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
                if (mode === "draw") { chart.drag(p.x, p.y); px = p.x; py = p.y; return }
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
                if (mode === "draw" && !(a.pressed || b.pressed)) { chart.release(); mode = ""; return }
                if (a.pressed || b.pressed) {      // one of two is still down: go on moving with it
                    begin(a.pressed ? a : b); mode = "pan"; return
                }
                const now = Date.now(), still = Math.hypot(px - sx, py - sy) < 8
                if (mode === "pan" && Math.abs(vx) > 0.15 && now - lastT < 60) { throwing.v = vx; throwing.restart() }
                else if (mode === "axis" && still) { if (now - tapT < 350) chart.autoPrice(); tapT = now }
                else if (mode === "cross" && still && !hold.fired) chart.clearCross()
                else if (mode === "wait" && still && !hold.fired) chart.choose(sx, sy)
                hold.fired = false
                mode = ""
            }
            onCanceled: { hold.stop(); hold.fired = false; if (mode === "draw") chart.release(); mode = "" }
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
        Item {                                       // logarithmic prices, at the foot of their column
            visible: page.win.tf === "1d" || page.win.tf === "1w"
            x: area.plot; y: (page.sc.timeTop || 0) - 8; width: chart.axisWidth; height: 34
            Rectangle {
                anchors.centerIn: parent; anchors.verticalCenterOffset: 4
                width: 46; height: 22; radius: 11
                color: page.win.log ? Theme.up : tapLog.pressed ? Theme.highest : Theme.card
                T { anchors.centerIn: parent; text: "LOG"; font.pixelSize: 11; font.bold: true; color: page.win.log ? "#000000" : Theme.fgDim }
            }
            MouseArea { id: tapLog; anchors.fill: parent; onClicked: page.win.toggleLog() }
        }
        WheelHandler { onWheel: e => chart.zoom(Math.exp(e.angleDelta.y / 800), e.x) }

        // ── Drawings ────────────────────────────────────────────────────
        Rectangle {                                  // the one chosen: colour, delete
            visible: chart.selected && chart.tool === ""
            x: 8; y: (page.sc.ph || 0) - 60; width: rowEdit.width + 24; height: 44; radius: 22; color: Theme.card
            Row {
                id: rowEdit
                anchors.centerIn: parent; spacing: 8
                Repeater {
                    model: ["#2196f3", "#00ffb7", "#ff6b6b", "#ffd166", "#ff5ad8", "#9575cd", "#e4e8e6"]
                    delegate: Rectangle {
                        required property string modelData
                        anchors.verticalCenter: parent.verticalCenter
                        width: 28; height: 28; radius: 14; color: modelData
                        MouseArea { anchors { fill: parent; margins: -4 } onClicked: chart.paintSelected(parent.modelData) }
                    }
                }
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 34; height: 34; radius: 17; color: tapDel.pressed ? Theme.highest : Theme.high
                    Sym { anchors.centerIn: parent; text: "delete"; font.pixelSize: 20; color: Theme.down }
                    MouseArea { id: tapDel; anchors.fill: parent; onClicked: chart.removeSelected() }
                }
            }
        }
        T {
            visible: chart.tool !== ""
            anchors.horizontalCenter: parent.horizontalCenter; y: 40
            text: chart.pending ? "Toca donde acaba" : "Arrastra o toca dos puntos"
            font.pixelSize: 12; color: Theme.fg
            Rectangle { z: -1; anchors { fill: parent; margins: -6 } radius: 12; color: "#b0000000" }
        }
        Rectangle {
            visible: page.sc.away === true || chart.manual
            anchors { right: parent.right; rightMargin: chart.axisWidth + 12 }
            y: (page.sc.ph || 0) - 60; width: 44; height: 44; radius: 22
            color: tapLive.pressed ? Theme.highest : Theme.high
            Sym { anchors.centerIn: parent; text: "last_page"; color: Theme.up }
            MouseArea { id: tapLive; anchors.fill: parent; onClicked: chart.goLive() }
        }
    }

    // ── What the pills unfold, over the chart ───────────────────────────
    MouseArea { anchors { fill: parent; topMargin: page.headH } enabled: page.menu !== ""; visible: enabled; onPressed: page.menu = "" }
    component Unfold: Rectangle {
        property string key
        property real k: page.menu === key ? 1 : 0
        Behavior on k { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
        y: page.pillY + page.pillH + 6
        visible: k > 0; opacity: k
        scale: 0.9 + 0.1 * k; transformOrigin: Item.TopLeft
        radius: 26; color: Theme.card; border { width: 1; color: Theme.highest }
        MouseArea { anchors.fill: parent }
    }
    Unfold {
        key: "tf"
        x: 8; width: tfs.width + 16; height: 60
        Row {
            id: tfs
            x: 8; y: 8; spacing: 4
            Repeater {
                model: ["1m", "5m", "15m", "1h", "4h", "1d", "1w"]
                Rectangle {
                    id: pill
                    required property string modelData
                    readonly property bool on: modelData === page.win.tf
                    width: 54; height: 44; radius: 22
                    color: on ? Theme.up : tapTf.pressed ? Theme.highest : "transparent"
                    T { anchors.centerIn: parent; text: pill.modelData; font.bold: pill.on; color: pill.on ? "#000000" : Theme.fg }
                    MouseArea { id: tapTf; anchors.fill: parent; onClicked: { page.menu = ""; page.win.setTf(pill.modelData) } }
                }
            }
        }
    }
    Unfold {
        key: "draw"
        x: Math.min(pencil.x, page.width - width - 8); width: 316; height: toolGrid.height + 16
        Grid {
            id: toolGrid
            x: 8; y: 8; columns: 2; spacing: 4
            Repeater {
                model: page.tools.concat([["", "Borrar todo", "delete_sweep"]])
                Rectangle {
                    id: tl
                    required property var modelData
                    readonly property bool wipe: modelData[0] === ""
                    property bool armed: false          // all of them go: it asks for a second tap
                    readonly property color ink: armed ? "#000000" : wipe ? Theme.down : Theme.fg
                    width: 148; height: 48; radius: 20
                    color: armed ? "#ffd166" : tapTool.pressed ? Theme.highest : "transparent"
                    Sym { id: tlIcon; x: 10; width: 24; height: parent.height; text: tl.modelData[2]; font.pixelSize: 21; color: tl.wipe ? tl.ink : Theme.up; rotation: tl.modelData[0] === "vline" ? 90 : 0 }
                    T { x: 42; height: parent.height; text: tl.armed ? "¿Seguro?" : tl.modelData[1]; font.pixelSize: 14; color: tl.ink }
                    Timer { running: tl.armed; interval: 3000; onTriggered: tl.armed = false }
                    MouseArea {
                        id: tapTool
                        anchors.fill: parent
                        onClicked: {
                            if (!tl.wipe) chart.pickTool(tl.modelData[0])
                            else if (!tl.armed) { tl.armed = true; return }
                            else { tl.armed = false; chart.clearDrawings() }
                            page.menu = ""
                        }
                    }
                }
            }
        }
    }

    IndicatorSheet { id: sheet; anchors.fill: parent; win: page.win; onEditScripts: { sheet.open = false; scripts.open = true } }
    ScriptSheet { id: scripts; anchors.fill: parent; win: page.win; chart: chart }
    property alias sheetOpen: sheet.open
    property alias scriptsOpen: scripts.open
    function scriptsBack() { scripts.back() }
    function showScripts(i) { scripts.open = true; if (i >= 0) scripts.edit(i) }
}
