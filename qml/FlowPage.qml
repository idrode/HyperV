// Where the money goes: open interest in and out, and how the chosen coin
// is positioned. A tap chooses a coin, another opens its chart.
import QtQuick
import HyperV

MarketPage {
    id: page
    view: "flow"
    property string span: "h1"
    property string sort: "rot"
    args: ({ win: span, sort: sort, desc: true })
    readonly property var rows: d ? d.rows : []
    readonly property var pos: { Market.rev; page.win.coin; return visible ? JSON.parse(Market.view("position", "")) : null }

    Row {
        id: head
        x: 12; y: 8; spacing: 8; z: 5
        CoinPicker { win: page.win; width: 140 }
        Seg { width: page.width - 24 - 148; height: 44; value: page.span; options: [["h1", "1 h"], ["h4", "4 h"], ["d1", "24 h"]]; onChosen: k => page.span = k }
    }
    Rectangle {
        id: panel
        x: 12; y: 60; width: page.wide ? page.width * 0.45 : page.width - 24
        height: page.wide ? page.height - 70 : lines.implicitHeight + 20
        radius: 20; color: Theme.card; clip: true
        Column {
            id: lines
            x: 14; y: 10; width: parent.width - 28; spacing: 7
            Item {
                width: parent.width; height: 26
                T { height: parent.height; text: page.pos ? page.pos.coin + "  " + page.pos.px : page.win.coin; font.bold: true; font.pixelSize: 16 }
                T { anchors.right: parent.right; height: parent.height; text: "Ver gráfico"; font.pixelSize: 13; color: Theme.up
                    MouseArea { anchors { fill: parent; margins: -8 } onClicked: page.win.openCoin(page.win.coin) } }
            }
            Repeater {
                model: page.pos ? page.pos.lines.length : 0
                delegate: Item {
                    id: ln
                    required property int index
                    readonly property var l: page.pos && page.pos.lines[index] || ["", [], "", 0]
                    width: lines.width; height: words.height
                    T { width: 78; text: ln.l[0]; font.pixelSize: 12; color: Theme.fgDim }
                    Flow {
                        id: words
                        x: 80; width: parent.width - 80; spacing: 5
                        Repeater { model: ln.l[1]; T { required property var modelData; text: modelData[0]; font.pixelSize: 12; color: modelData[1] ? page.tone(modelData[1]) : Theme.fg } }
                        Rectangle {
                            visible: ln.l[2] !== ""; width: wt.implicitWidth + 14; height: 18; radius: 9; color: page.tone(ln.l[3])
                            T { id: wt; anchors.centerIn: parent; text: ln.l[2]; font.pixelSize: 10; font.bold: true; color: "#000000" }
                        }
                    }
                }
            }
        }
    }
    Seg {
        id: order
        x: page.wide ? panel.width + 24 : 12; y: page.wide ? 60 : panel.y + panel.height + 8; width: page.width - x - 12; height: 36
        value: page.sort; options: [["rot", "Dinero movido"], ["conf", "Confluencia"], ["fuel", "Combustible"]]; onChosen: k => { page.sort = k; list.positionViewAtBeginning() }
    }
    Item {
        id: cols
        anchors { left: order.left; right: order.right; top: order.bottom; topMargin: 6 }
        height: 16
        T { x: 10; text: page.d && page.d.note ? page.d.note : "Moneda"; font.pixelSize: 11; color: Theme.fgDim }
        T { anchors { right: parent.right; rightMargin: 12 + 2 * list.unit } visible: !(page.d && page.d.note); text: "Entra / sale"; font.pixelSize: 11; color: Theme.fgDim }
        T { anchors { right: parent.right; rightMargin: 12 + list.unit } text: "Carácter"; font.pixelSize: 11; color: Theme.fgDim }
        T { anchors { right: parent.right; rightMargin: 12 } text: "Ballenas / score"; font.pixelSize: 11; color: Theme.fgDim }
    }
    ListView {
        id: list
        readonly property real unit: Math.min(170, width * 0.24)
        anchors { left: order.left; right: order.right; top: cols.bottom; topMargin: 4; bottom: parent.bottom }
        clip: true; spacing: 4
        model: page.rows.length
        delegate: Rectangle {
            id: row
            required property int index
            readonly property var r: page.rows[index] || ({ n: "", u: ["", 0], p: ["", 0], vol: "", act: "", wl: ["", 0], bull: 0, bear: 0, of: 0 })
            width: list.width; height: 52; radius: 16
            color: tap.pressed ? Theme.highest : r.n === page.win.coin ? Theme.high : Theme.card
            T { x: 12; height: parent.height; text: row.r.n; font.pixelSize: 16; font.bold: true }
            Two { anchors { right: parent.right; rightMargin: 12 + 2 * list.unit } width: list.unit; a: row.r.u; b: row.r.p }
            Two { anchors { right: parent.right; rightMargin: 12 + list.unit } width: list.unit; big: 13; a: [row.r.act, 0]; b: ["vol. " + row.r.vol, 0] }
            Two { anchors { right: parent.right; rightMargin: 12 } width: list.unit; big: 13; a: row.r.wl; b: [row.r.of ? row.r.bull + "▲ " + row.r.bear + "▼ de " + row.r.of : "—", row.r.bull - row.r.bear] }
            MouseArea { id: tap; anchors.fill: parent; onClicked: row.r.n === page.win.coin ? page.win.openCoin(row.r.n) : page.win.chooseCoin(row.r.n) }
        }
        footer: Item { height: 12 }
    }
}
