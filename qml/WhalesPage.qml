// The positions of the 100 richest accounts. A tap follows the account.
import QtQuick
import HyperV

MarketPage {
    id: page
    view: "whales"
    property string sort: "ntl"
    property string coin: ""
    args: ({ sort: sort, coin: coin })
    readonly property var rows: d ? d.rows : []

    Seg { id: seg; x: 12; y: 8; width: parent.width - 24; value: page.sort; options: [["ntl", "Tamaño"], ["best", "Ganan más"], ["worst", "Pierden más"]]; onChosen: k => { page.sort = k; list.positionViewAtBeginning() } }
    T { id: note; x: 18; y: 54; font.pixelSize: 12; color: Theme.fgDim; text: page.d ? page.d.note : "" }
    ListView {
        id: top
        anchors { left: parent.left; right: parent.right; top: note.bottom; topMargin: 6; leftMargin: 12; rightMargin: 12 }
        height: count ? 58 : 0; orientation: ListView.Horizontal; spacing: 6; clip: true
        model: page.d ? page.d.top.length : 0
        delegate: Rectangle {
            id: c
            required property int index
            readonly property var i: page.d.top[index] || ({ n: "", v: "", l: 0 })
            readonly property bool on: page.coin === i.n
            width: 112; height: 58; radius: 16; color: on ? Theme.highest : Theme.card; border.width: on ? 1 : 0; border.color: Theme.up
            T { x: 10; y: 6; text: c.i.n; font.bold: true; font.pixelSize: 13; width: 50; elide: Text.ElideRight }
            T { anchors.right: parent.right; anchors.rightMargin: 10; y: 6; text: Math.round(c.i.l * 100) + " % L"; font.pixelSize: 11; color: c.i.l >= 0.5 ? Theme.up : Theme.down }
            T { x: 10; y: 25; text: c.i.v; font.pixelSize: 11; color: Theme.fgDim }
            Rectangle { x: 10; y: 46; width: 92; height: 5; radius: 2.5; color: Theme.down; Rectangle { width: parent.width * c.i.l; height: 5; radius: 2.5; color: Theme.up } }
            MouseArea { anchors.fill: parent; onClicked: { page.coin = c.on ? "" : c.i.n; list.positionViewAtBeginning() } }
        }
    }
    ListView {
        id: list
        readonly property real unit: Math.min(190, width * 0.24)
        anchors { left: parent.left; right: parent.right; top: top.bottom; topMargin: 8; bottom: parent.bottom; leftMargin: 12; rightMargin: 12 }
        clip: true; spacing: 4
        model: page.rows.length
        delegate: Rectangle {
            id: row
            required property int index
            readonly property var r: page.rows[index] || ({ who: "", n: "", acc: "", v: "", in: "", liq: "", lev: "", pnl: ["", 0], roe: ["", 0], sum: ["", 0] })
            width: list.width; height: 62; radius: 16; color: tap.pressed ? Theme.highest : Theme.card
            Coin { x: 18; width: 28; anchors.verticalCenter: parent.verticalCenter; base: row.r.n }
            Rectangle { x: 8; anchors.verticalCenter: parent.verticalCenter; width: 4; height: 38; radius: 2; color: row.r.long ? Theme.up : Theme.down }
            Column {
                x: 54; anchors.verticalCenter: parent.verticalCenter; spacing: 2
                Row { spacing: 6
                    T { text: row.r.n; font.pixelSize: 15; font.bold: true }
                    T { text: (row.r.long ? "Largo " : "Corto ") + row.r.lev; font.pixelSize: 12; color: row.r.long ? Theme.up : Theme.down; height: parent.height } }
                T { text: row.r.who + " · " + row.r.acc; font.pixelSize: 11; color: Theme.fgDim }
            }
            Two { anchors { right: parent.right; rightMargin: 12 + 2 * list.unit - 20 } width: list.unit; big: 13; a: [row.r.in, 0]; b: ["liq. " + row.r.liq, 0] }
            Two { anchors { right: parent.right; rightMargin: 12 + list.unit - 10 } width: list.unit - 10; big: 13; a: [row.r.v, 0]; b: page.sort === "ntl" ? row.r.roe : [row.r.sum[0] + " total", row.r.sum[1]] }
            Two { anchors { right: parent.right; rightMargin: 12 } width: list.unit - 10; big: 13; a: row.r.pnl; b: ["sin cerrar", 0] }
            MouseArea { id: tap; anchors.fill: parent; onClicked: page.win.follow(row.r.addr) }
        }
        footer: Item { height: 12 }
    }
}
