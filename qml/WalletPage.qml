// Any account, only to look at: balance, positions, results and transfers.
import QtQuick
import QtQuick.Layouts
import HyperV

MarketPage {
    id: page
    view: "wallet"
    property string sort: "ntl"
    args: ({ sort: sort, addr: win.account })
    readonly property bool full: !!d && !!d.stats
    readonly property bool kept: win.accounts.indexOf(win.account) >= 0
    component Head: T { font.pixelSize: 16; font.bold: true; topPadding: 12; leftPadding: 4 }
    component Stats: GridLayout {
        id: g
        property var items: []
        width: parent.width; columns: page.wide ? 6 : 3; columnSpacing: 6; rowSpacing: 6
        Repeater {
            model: g.items
            Rectangle {
                id: s
                required property var modelData
                Layout.fillWidth: true; Layout.preferredWidth: 1
                height: 54; radius: 16; color: Theme.card
                T { x: 12; y: 7; text: s.modelData[0]; font.pixelSize: 11; color: Theme.fgDim }
                T { x: 12; y: 25; text: s.modelData[1]; font.pixelSize: 15; font.bold: true; color: s.modelData[0] === "Ganado" ? (s.modelData[1][0] === "−" ? Theme.down : Theme.up) : Theme.fg }
            }
        }
    }

    Row {
        id: head
        x: 12; y: 8; width: parent.width - 24; spacing: 8
        IconButton { id: backB; visible: page.win.before.length > 0; icon: "arrow_back"; onClicked: page.win.followBack() }
        Field { id: addr; width: parent.width - (backB.visible ? 52 : 0) - (page.full ? 52 : 0); icon: "account_balance_wallet"; hint: "Dirección 0x…"
            text: page.win.account
            onDone: { const a = text.trim(); if (/^0x[0-9a-fA-F]{40}$/.test(a)) page.win.follow(a); else if (a !== "") page.win.toast("Esa dirección no es válida"); text = Qt.binding(() => page.win.account) } }
        IconButton { visible: page.full; icon: "star"; filled: page.kept; on: page.kept; onClicked: page.win.keepAccount(page.win.account) }
    }
    ListView {
        id: saved
        anchors { left: parent.left; right: parent.right; top: head.bottom; topMargin: 8; leftMargin: 12; rightMargin: 12 }
        height: count ? 34 : 0; orientation: ListView.Horizontal; spacing: 6; clip: true
        model: page.win.accounts
        delegate: Rectangle {
            id: k
            required property string modelData
            readonly property bool on: modelData === page.win.account
            width: kt.implicitWidth + 24; height: 34; radius: 17; color: on ? Theme.up : Theme.card
            T { id: kt; anchors.centerIn: parent; text: k.modelData.slice(0, 6) + "…" + k.modelData.slice(-4); font.pixelSize: 12; color: k.on ? "#000000" : Theme.fgDim }
            MouseArea { anchors.fill: parent; onClicked: page.win.follow(k.modelData) }
        }
    }
    T { visible: !page.full; anchors.centerIn: parent; width: parent.width - 80; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap; color: Theme.fgDim; text: page.d ? page.d.note || "" : "" }
    Flickable {
        anchors { left: parent.left; right: parent.right; top: saved.bottom; topMargin: 8; bottom: parent.bottom; leftMargin: 12; rightMargin: 12 }
        visible: page.full; clip: true
        contentHeight: all.height + 16
        Column {
            id: all
            width: parent.width; spacing: 6
            T { visible: !!page.d && !!page.d.error; text: page.d ? page.d.error || "" : ""; color: Theme.down; font.pixelSize: 12; width: parent.width; wrapMode: Text.Wrap }
            Stats { items: page.full ? page.d.stats : [] }
            Item { width: parent.width; height: 44
                Head { text: "Posiciones" }
                Seg { anchors.right: parent.right; anchors.bottom: parent.bottom; width: 290; height: 32; size: 12; value: page.sort; options: [["ntl", "Tamaño"], ["roe", "Ganancia"], ["age", "Reciente"]]; onChosen: v => page.sort = v } }
            T { visible: page.full && page.d.pos.length === 0; text: "Sin posiciones abiertas"; color: Theme.fgDim; leftPadding: 4 }
            Repeater {
                model: page.full ? page.d.pos.length : 0
                Rectangle {
                    id: po
                    required property int index
                    readonly property var r: page.full && page.d.pos[index] || ({ n: "", lev: "", v: "", size: "", in: "", mark: "", liq: "", dist: ["", 0], pnl: ["", 0], roe: ["", 0], fund: ["", 0], age: "" })
                    width: all.width; height: 92; radius: 18; color: pt.pressed ? Theme.highest : Theme.card
                    Rectangle { x: 8; anchors.verticalCenter: parent.verticalCenter; width: 4; height: 66; radius: 2; color: po.r.long ? Theme.up : Theme.down }
                    Row { x: 22; y: 10; spacing: 7
                        T { text: po.r.n; font.pixelSize: 16; font.bold: true }
                        T { text: (po.r.long ? "Largo " : "Corto ") + po.r.lev; font.pixelSize: 12; color: po.r.long ? Theme.up : Theme.down; height: parent.height }
                        T { visible: po.r.new === true; text: "nueva"; font.pixelSize: 11; color: Theme.accent; height: parent.height } }
                    T { x: 22; y: 36; font.pixelSize: 12; color: Theme.fgDim; text: po.r.v + " · " + po.r.size + " · hace " + po.r.age }
                    Row { x: 22; y: 60; spacing: 5
                        T { font.pixelSize: 12; color: Theme.fgDim; text: "Entrada " + po.r.in + " · ahora " + po.r.mark + " · liq. " + po.r.liq }
                        T { font.pixelSize: 12; text: po.r.dist[0]; color: page.tone(po.r.dist[1]) } }
                    T { anchors { right: parent.right; rightMargin: 14 } y: 10; text: po.r.pnl[0]; font.pixelSize: 16; font.bold: true; color: page.tone(po.r.pnl[1]) }
                    T { anchors { right: parent.right; rightMargin: 14 } y: 36; text: po.r.roe[0]; font.pixelSize: 13; color: page.tone(po.r.roe[1]) }
                    T { anchors { right: parent.right; rightMargin: 14 } y: 60; text: "funding " + po.r.fund[0]; font.pixelSize: 11; color: Theme.fgDim; visible: page.wide }
                    MouseArea { id: pt; anchors.fill: parent; onClicked: page.win.openCoin(po.r.n) }
                }
            }
            Head { text: "Historial" }
            Stats { items: page.full ? page.d.hist : [] }
            Repeater {
                model: page.full ? page.d.fills : []
                Item {
                    id: fi
                    required property var modelData
                    width: all.width; height: 40
                    T { x: 4; y: 2; text: fi.modelData.n; font.pixelSize: 14; font.bold: true }
                    T { x: 4; y: 21; text: fi.modelData.t; font.pixelSize: 11; color: Theme.fgDim }
                    T { x: 130; height: parent.height; text: fi.modelData.dir[0]; font.pixelSize: 13; color: page.tone(fi.modelData.dir[1]) }
                    Two { anchors.right: parent.right; anchors.rightMargin: 110; width: 130; big: 13; a: [fi.modelData.px, 0]; b: [fi.modelData.sz, 0] }
                    T { anchors.right: parent.right; anchors.rightMargin: 4; height: parent.height; text: fi.modelData.pnl[0]; font.pixelSize: 13; color: page.tone(fi.modelData.pnl[1]) }
                }
            }
            Repeater {
                model: page.full ? [["Le enviaron fondos", page.d.from], ["Envió fondos a", page.d.to]] : []
                Column {
                    id: rel
                    required property var modelData
                    width: all.width; visible: modelData[1].length > 0
                    Head { text: rel.modelData[0] }
                    Repeater {
                        model: rel.modelData[1]
                        Rectangle {
                            id: rr
                            required property var modelData
                            width: rel.width; height: 42; radius: 14; color: rt.pressed ? Theme.highest : "transparent"
                            T { x: 4; height: parent.height; text: rr.modelData.who + "  " + rr.modelData.k; font.pixelSize: 14; color: Theme.accent }
                            Two { anchors.right: parent.right; anchors.rightMargin: 4; width: 160; big: 13; a: [rr.modelData.v, 0]; b: [rr.modelData.t, 0] }
                            MouseArea { id: rt; anchors.fill: parent; onClicked: page.win.follow(rr.modelData.addr) }
                        }
                    }
                }
            }
        }
    }
}
