// The watchlist, and the search to add to it.
import QtQuick
import HyperV
import QtQuick.Controls.Basic

Item {
    id: page
    required property var win
    readonly property bool searching: field.text !== ""
    property var found: []
    function look() { found = field.text !== "" ? JSON.parse(Hub.search(field.text)) : [] }
    function type(t) { field.text = t }
    function clear() { field.text = ""; field.focus = false }
    Connections { target: Hub; function onKnownChanged() { page.look() } }

    Row {
        id: head
        x: 16; y: 10; width: parent.width - 32; height: 52; spacing: 10
        Rectangle {
            width: parent.width - 62; height: 52; radius: 26; color: Theme.card
            Sym { x: 16; height: parent.height; text: "search"; color: Theme.fgDim }
            TextInput {
                id: field
                anchors { fill: parent; leftMargin: 52; rightMargin: 48 }
                verticalAlignment: TextInput.AlignVCenter
                font.family: Theme.font; font.pixelSize: 16; color: Theme.fg
                clip: true
                inputMethodHints: Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase
                onTextChanged: page.look()
                T { anchors.fill: parent; text: "Buscar moneda"; font.pixelSize: 16; color: Theme.fgDim; visible: field.text === "" }
            }
            Sym { anchors.right: parent.right; width: 48; height: parent.height; text: "close"; visible: page.searching; color: Theme.fgDim
                MouseArea { anchors.fill: parent; onClicked: page.clear() } }
        }
        Rectangle {
            width: 52; height: 52; radius: 26; color: back.pressed ? Theme.highest : Theme.card
            Sym { anchors.centerIn: parent; text: "candlestick_chart" }
            MouseArea { id: back; anchors.fill: parent; onClicked: page.win.showChart() }
        }
    }

    T {
        anchors.centerIn: rows; z: 1
        visible: page.searching && page.found.length === 0
        text: Hub.known > 0 ? "Sin resultados" : "Cargando símbolos…"; color: Theme.fgDim
    }
    ListView {
        id: rows
        anchors { top: head.bottom; topMargin: 10; left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: 16; rightMargin: 16 }
        clip: true
        model: page.searching ? page.found : JSON.parse(Hub.list)
        spacing: 6
        delegate: Rectangle {
            id: row
            required property string modelData
            readonly property var about: JSON.parse(Hub.describe(modelData))
            readonly property var price: page.win.prices[modelData]
            readonly property bool saved: page.win.saved.indexOf(modelData) >= 0
            width: rows.width; height: 66; radius: 20
            color: tap.pressed ? Theme.highest : modelData === page.win.symbol ? Theme.high : Theme.card
            Coin { id: coin; x: 14; anchors.verticalCenter: parent.verticalCenter; base: row.about[0] }
            Column {
                anchors { left: coin.right; leftMargin: 12; verticalCenter: parent.verticalCenter }
                spacing: 1
                Row {
                    spacing: 6
                    T { text: row.about[0]; font.pixelSize: 17; font.bold: true }
                    T { text: row.about[1]; font.pixelSize: 12; color: Theme.fgDim; height: parent.height }
                }
                T { text: row.about[2]; font.pixelSize: 11; color: Theme.fgDim }
            }
            Column {
                visible: !page.searching && !!row.price
                anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
                spacing: 1
                T { anchors.right: parent.right; text: row.price ? row.price.last : ""; font.pixelSize: 16 }
                T { anchors.right: parent.right; text: row.price ? row.price.pct : ""; font.pixelSize: 13; color: row.price && row.price.up ? Theme.up : Theme.down }
            }
            MouseArea { id: tap; anchors.fill: parent; onClicked: page.win.openSymbol(row.modelData) }
            Sym {
                visible: page.searching
                anchors.right: parent.right; width: 60; height: parent.height
                text: "star"; filled: row.saved; color: row.saved ? Theme.up : Theme.fgDim
                MouseArea { anchors.fill: parent; onClicked: Hub.toggle(row.modelData) }
            }
        }
        footer: Item { height: 20 }
    }
}
