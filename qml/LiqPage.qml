// Where the positions would be liquidated (an estimate), and the density of
// levels by jumps of the open interest.
import QtQuick
import HyperV

MarketPage {
    id: page
    view: "liq"
    property string range: "0.15"
    readonly property int lines: Math.max(10, Math.floor(map.height / 15))
    args: ({ range: +range, n: lines })
    readonly property var rows: d && d.rows ? d.rows : []

    Row {
        id: head
        x: 12; y: 8; spacing: 8; z: 5
        CoinPicker { id: pick; win: page.win; width: 140; parent: head }
        Seg { width: (page.width - 24 - 140 - 16) * 0.54; height: 44; value: page.range; options: [["0.05", "±5 %"], ["0.15", "±15 %"], ["0.3", "±30 %"]]; onChosen: k => page.range = k }
        Seg { width: (page.width - 24 - 140 - 16) * 0.46; height: 44; value: page.win.interval; options: [["15m", "15m"], ["1h", "1h"], ["4h", "4h"]]; onChosen: k => page.win.setInterval(k) }
    }
    T { id: title; x: 18; y: 58; font.pixelSize: 12; color: Theme.fgDim; text: page.d ? page.d.title || page.d.note || "" : "" }
    T { anchors.right: parent.right; anchors.rightMargin: 18; y: 58; font.pixelSize: 12; color: "#ffd166"; text: "Estimado" }

    Item {
        id: map
        anchors { left: parent.left; top: title.bottom; topMargin: 6; leftMargin: 10 }
        width: page.wide ? page.width * 0.6 : page.width - 20
        height: page.wide ? page.height - y - 8 : (page.height - y) * 0.62
        readonly property real cell: height / Math.max(1, page.rows.length)
        readonly property real room: width - 74 - 70
        Repeater {
            model: page.rows.length
            delegate: Item {
                id: l
                required property int index
                readonly property var r: page.rows[index] || ({ px: "", l: 0, s: 0, w: 0, t: "" })
                y: index * map.cell; width: map.width; height: map.cell
                T { width: 68; horizontalAlignment: Text.AlignRight; height: parent.height; text: l.r.px; font.pixelSize: 10; color: Theme.fgDim }
                Rectangle { id: a; x: 74; y: 1; height: parent.height - 2; width: l.r.l * map.room; radius: 2; color: Theme.down; opacity: 0.4 + 0.6 * Math.min(1, l.r.l * 2) }
                Rectangle { id: b; anchors.left: a.right; y: 1; height: parent.height - 2; width: l.r.s * map.room; radius: 2; color: Theme.up; opacity: 0.4 + 0.6 * Math.min(1, l.r.s * 2) }
                Rectangle { id: w; anchors.left: b.right; y: 1; height: parent.height - 2; width: l.r.w > 0 ? Math.max(3, l.r.w * map.room) : 0; radius: 2; color: "#ff5ad8" }
                T { anchors { left: w.right; leftMargin: 5 } height: parent.height; text: l.r.t; font.pixelSize: 10; color: Theme.fgDim }
            }
        }
        Rectangle { visible: page.rows.length > 0; y: parent.height / 2; width: parent.width; height: 1; color: Theme.accent; opacity: 0.8 }
        Rectangle { visible: page.rows.length > 0; anchors.right: parent.right; y: parent.height / 2 - 11; height: 22; width: mk.implicitWidth + 14; radius: 6; color: Theme.accent
            T { id: mk; anchors.centerIn: parent; text: page.d && page.d.mark ? page.d.mark : ""; font.pixelSize: 11; font.bold: true; color: "#000000" } }
    }
    Row {
        id: key
        x: page.wide ? map.width + 26 : 18; y: page.wide ? 58 : map.y + map.height + 6; spacing: 14
        Repeater {
            model: [[Theme.down, "Largos"], [Theme.up, "Cortos"], ["#ff5ad8", "Ballenas (real)"]]
            Row { id: k; required property var modelData; spacing: 5
                Rectangle { width: 10; height: 10; radius: 3; color: k.modelData[0]; anchors.verticalCenter: parent.verticalCenter }
                T { text: k.modelData[1]; font.pixelSize: 11; color: Theme.fgDim } }
        }
    }
    Rectangle {
        id: dens
        readonly property var v: page.d && page.d.dens ? page.d.dens : ({})
        anchors { right: parent.right; rightMargin: 12; top: key.bottom; topMargin: 8; bottom: parent.bottom; bottomMargin: 10 }
        width: page.wide ? page.width - map.width - 38 : page.width - 24
        radius: 20; color: Theme.card; clip: true
        Column {
            id: dh
            x: 14; y: 10; width: parent.width - 28; spacing: 2
            T { text: "Densidad por ΔOI"; font.bold: true }
            T { width: parent.width; wrapMode: Text.Wrap; font.pixelSize: 11; color: Theme.fgDim; text: dens.v.info || dens.v.note || "" }
        }
        ListView {
            anchors { fill: parent; topMargin: dh.height + 18; leftMargin: 14; rightMargin: 14; bottomMargin: 6 }
            clip: true
            model: dens.v.rows ? dens.v.rows.length : 0
            delegate: Item {
                id: lv
                required property int index
                readonly property var r: dens.v.rows && dens.v.rows[index] || ({ px: "", d: ["", 0], k: 0, f: 0 })
                width: ListView.view.width; height: 26
                T { height: parent.height; text: lv.r.px; font.pixelSize: 13 }
                T { x: 100; height: parent.height; text: lv.r.d[0]; font.pixelSize: 13; color: page.tone(lv.r.d[1]) }
                Rectangle { x: 190; anchors.verticalCenter: parent.verticalCenter; height: 8; radius: 4; width: Math.max(4, lv.r.f * (parent.width - 230)); color: Theme.accent; opacity: 0.3 + 0.7 * lv.r.f }
                T { anchors.right: parent.right; height: parent.height; text: lv.r.k; font.pixelSize: 12; color: Theme.fgDim }
            }
        }
    }
}
