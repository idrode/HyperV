// What the coin's pill unfolds, downwards: the search on top and, under it, the
// favourites with their price; with something typed, every coin there is.
import QtQuick
import HyperV

Rectangle {
    id: panel
    required property var win
    property bool open: false
    property real room: 400                  // the most it may take; with few favourites, less
    property real full: searching ? room : Math.min(room, 72 + 60 * Math.max(2, win.saved.length))
    Behavior on full { enabled: panel.k === 1; NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
    signal done()
    property real k: open ? 1 : 0
    Behavior on k { NumberAnimation { duration: 240; easing.type: Easing.OutCubic } }
    readonly property bool searching: search.text !== ""
    property var found: []
    function look() { found = searching ? JSON.parse(Hub.search(search.text)) : [] }
    onOpenChanged: { if (open) rows.positionViewAtBeginning(); else search.input.focus = false }
    onVisibleChanged: if (!visible) search.text = ""
    Connections { target: Hub; enabled: panel.visible; function onKnownChanged() { panel.look() } }

    visible: k > 0; opacity: Math.min(1, k * 2)
    height: full * k; clip: true
    radius: 26; color: Theme.card; border { width: 1; color: Theme.highest }
    MouseArea { anchors.fill: parent }

    Field { id: search; x: 10; y: 10; width: parent.width - 20; color: Theme.high; hint: "Buscar moneda"; onTextChanged: panel.look(); onDone: if (panel.searching && panel.found.length) panel.pick(panel.found[0]) }
    function pick(s) { done(); win.openSymbol(s) }
    ListView {
        id: rows
        x: 10; y: 62; width: parent.width - 20; height: panel.full - 72
        clip: true; spacing: 2
        model: panel.searching ? panel.found : panel.win.saved
        delegate: Rectangle {
            id: row
            required property string modelData
            readonly property var about: JSON.parse(Hub.describe(modelData))
            readonly property var price: panel.win.prices[modelData]
            readonly property bool saved: panel.win.saved.indexOf(modelData) >= 0
            width: rows.width; height: 58; radius: 18
            color: tap.pressed ? Theme.highest : modelData === panel.win.symbol ? Theme.high : "transparent"
            Coin { id: coin; x: 10; anchors.verticalCenter: parent.verticalCenter; base: row.about[0] }
            Column {
                anchors { left: coin.right; leftMargin: 12; verticalCenter: parent.verticalCenter }
                T { text: row.about[0] + (row.about[1] ? "/" + row.about[1] : ""); font.pixelSize: 16; font.bold: true }
                T { text: row.about[2]; font.pixelSize: 11; color: Theme.fgDim }
            }
            Column {
                visible: !!row.price
                anchors { right: star.left; rightMargin: 4; verticalCenter: parent.verticalCenter }
                T { anchors.right: parent.right; text: row.price ? row.price.last : ""; font.pixelSize: 15 }
                T { anchors.right: parent.right; text: row.price ? row.price.pct : ""; font.pixelSize: 12; color: row.price && row.price.up ? Theme.up : Theme.down }
            }
            MouseArea { id: tap; anchors.fill: parent; onClicked: panel.pick(row.modelData) }
            Sym {
                id: star
                anchors.right: parent.right; width: 48; height: parent.height
                text: "star"; filled: row.saved; font.pixelSize: 21; color: row.saved ? Theme.up : Theme.fgDim
                MouseArea { anchors.fill: parent; onClicked: Hub.toggle(row.modelData) }
            }
        }
    }
    T {
        anchors.horizontalCenter: parent.horizontalCenter; y: 100
        visible: rows.count === 0
        text: !panel.searching ? "Sin favoritas: busca una y márcala" : Hub.known > 0 ? "Sin resultados" : "Cargando símbolos…"; color: Theme.fgDim
    }
}
