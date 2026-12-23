// Every perpetual of Hyperliquid, by whatever one chooses.
import QtQuick
import HyperV

MarketPage {
    id: page
    view: "ranking"
    property string sort: "oi"
    property bool desc: true
    property bool setup: false            // the server's address
    args: ({ sort: sort, desc: desc, q: search.text })
    readonly property var rows: d ? d.rows : []
    readonly property var server: { Market.rev; return visible ? JSON.parse(Market.view("server", "")) : ({}) }

    Column {
        id: head
        x: 12; y: 8; width: parent.width - 24; spacing: 8
        Row {
            width: parent.width; spacing: 8
            Field { id: search; width: parent.width - 52; hint: page.d ? "Buscar entre " + page.d.total : "Buscar" }
            IconButton { icon: "dns"; on: page.setup; onClicked: page.setup = !page.setup }
        }
        Column {
            visible: page.setup; width: parent.width; spacing: 4
            Field {
                width: parent.width; icon: "dns"; hint: "http://dirección:8787"
                Component.onCompleted: text = Hub.setting("server")
                onDone: page.win.setServer(text)
            }
            T { leftPadding: 14; width: parent.width; wrapMode: Text.Wrap; font.pixelSize: 12; color: Theme.fgDim
                text: "Tu servidor de open interest: da el pasado que Hyperliquid no guarda (ΔOI, Flujo, densidad). " + (page.server.note || "") }
        }
        ListView {
            width: parent.width; height: 36; orientation: ListView.Horizontal; spacing: 6; clip: true
            model: [["oi", "OI"], ["vol", "Volumen"], ["chg", "24 h"], ["apr", "Funding"], ["prem", "Premium"], ["d5", "ΔOI 5 min"], ["d1h", "ΔOI 1 h"], ["px", "Precio"], ["coin", "Nombre"]]
            delegate: Rectangle {
                id: chip
                required property var modelData
                readonly property bool on: page.sort === modelData[0]
                width: name.implicitWidth + 28; height: 36; radius: 18; color: on ? Theme.up : Theme.card
                T { id: name; anchors.centerIn: parent; font.pixelSize: 13; font.bold: chip.on; color: chip.on ? "#000000" : Theme.fgDim; text: chip.modelData[1] + (chip.on ? page.desc ? " ↓" : " ↑" : "") }
                MouseArea { anchors.fill: parent; onClicked: { if (chip.on) page.desc = !page.desc; else { page.sort = chip.modelData[0]; page.desc = page.sort !== "coin" } list.positionViewAtBeginning() } }
            }
        }
        Item {
            width: parent.width; height: 18
            readonly property real u: list.unit
            T { x: 10; text: page.d && page.d.error ? "Sin conexión" : "Moneda"; font.pixelSize: 11; color: page.d && page.d.error ? Theme.down : Theme.fgDim }
            T { anchors { right: parent.right; rightMargin: 12 + 2 * parent.u } text: "Precio / 24 h"; font.pixelSize: 11; color: Theme.fgDim }
            T { anchors { right: parent.right; rightMargin: 12 + parent.u } text: "Funding / Prem."; font.pixelSize: 11; color: Theme.fgDim }
            T { anchors { right: parent.right; rightMargin: 12 } text: "ΔOI 1 h / 5 min"; font.pixelSize: 11; color: Theme.fgDim }
        }
    }
    ListView {
        id: list
        readonly property real unit: Math.min(180, width * 0.215)
        anchors { top: head.bottom; topMargin: 4; left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: 12; rightMargin: 12 }
        clip: true; spacing: 4
        model: page.rows.length          // a number: news change the texts, not the place
        delegate: Rectangle {
            id: row
            required property int index
            readonly property var r: page.rows[index] || ({ n: "", lev: "", px: "", oi: "", vol: "", chg: ["", 0], apr: ["", 0], prem: ["", 0], d1: ["", 0], d5: ["", 0], reg: ["", 0] })
            width: list.width; height: 60; radius: 16; color: tap.pressed ? Theme.highest : Theme.card
            Coin { x: 10; width: 30; anchors.verticalCenter: parent.verticalCenter; base: row.r.n }
            Column {
                x: 48; anchors.verticalCenter: parent.verticalCenter; spacing: 1
                width: row.width - 60 - 3 * list.unit
                Row {
                    spacing: 5
                    T { text: row.r.n; font.pixelSize: 16; font.bold: true }
                    T { text: row.r.lev; font.pixelSize: 11; color: Theme.fgDim; height: parent.height }
                }
                T { text: row.r.reg[0] || "OI " + row.r.oi; font.pixelSize: 11; color: page.tone(row.r.reg[1]) === Theme.fg ? Theme.fgDim : page.tone(row.r.reg[1]) }
                T { visible: row.r.reg[0] !== ""; text: "OI " + row.r.oi; font.pixelSize: 11; color: Theme.fgDim }
            }
            Two { anchors { right: parent.right; rightMargin: 12 + 2 * list.unit } width: list.unit + 10; a: [row.r.px, 0]; b: row.r.chg }
            Two { anchors { right: parent.right; rightMargin: 12 + list.unit } width: list.unit; a: row.r.apr; b: row.r.prem }
            Two { anchors { right: parent.right; rightMargin: 12 } width: list.unit; a: row.r.d1; b: row.r.d5 }
            MouseArea { id: tap; anchors.fill: parent; onClicked: page.win.openCoin(row.r.n) }
        }
        footer: Item { height: 12 }
    }
}
