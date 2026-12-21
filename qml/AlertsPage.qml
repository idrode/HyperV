// Price alerts: a new one for the chart's symbol, and the list.
import QtQuick
import HyperV

Item {
    id: page
    required property var win
    readonly property var about: JSON.parse(Hub.describe(win.symbol))
    readonly property var price: win.prices[win.symbol]
    property var rows: []
    function refresh() { const t = Hub.alert("list", ""); if (t !== was) { was = t; rows = JSON.parse(t); win.alertsChanged() } }
    property string was
    function add() {
        const e = Hub.alert("add", JSON.stringify({ symbol: win.symbol, price: num.text }))
        if (e !== "") { win.toast(e); return }
        num.text = ""; refresh()
    }
    onVisibleChanged: if (visible) refresh()
    Component.onCompleted: refresh()
    Timer { interval: 3000; repeat: true; running: page.visible; onTriggered: page.refresh() }

    Rectangle {
        id: head
        x: 12; y: 10; width: parent.width - 24; height: 118; radius: 22; color: Theme.card
        MouseArea { width: parent.width; height: 60; onClicked: page.win.showList() }
        Coin { id: c; x: 14; y: 14; base: page.about[0] }
        T { anchors { left: c.right; leftMargin: 10 } y: 12; text: page.about[0] + (page.about[1] ? "/" + page.about[1] : ""); font.bold: true }
        T { anchors { left: c.right; leftMargin: 10 } y: 33; text: page.about[2]; font.pixelSize: 11; color: Theme.fgDim }
        T { anchors { right: parent.right; rightMargin: 16 } y: 18; text: page.price ? page.price.last : "—"; font.pixelSize: 18; font.bold: true }
        Field { id: num; x: 12; y: 62; width: parent.width - 24 - 116; color: Theme.high; icon: "notifications"; hint: "Avisar cuando llegue a…"; input.inputMethodHints: Qt.ImhFormattedNumbersOnly; onDone: if (text !== "") page.add() }
        Btn { anchors { right: parent.right; rightMargin: 12 } y: 62; width: 108; main: true; text: "Añadir"; onClicked: { num.input.focus = false; page.add() } }
    }
    T { visible: page.rows.length === 0; anchors.centerIn: parent; width: parent.width - 80; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap; color: Theme.fgDim
        text: "Sin avisos. También puedes ponerlos en el gráfico: mantén el dedo y toca la campana." }
    ListView {
        id: list
        anchors { fill: parent; topMargin: 138; leftMargin: 12; rightMargin: 12 }
        clip: true; spacing: 6
        model: page.rows.length
        delegate: Rectangle {
            id: r
            required property int index
            readonly property var d: page.rows[index] || ({ base: "", kind: "", text: "", when: "" })
            width: list.width; height: 62; radius: 18; color: rt.pressed ? Theme.highest : Theme.card; opacity: d.waiting ? 1 : 0.6
            MouseArea { id: rt; anchors.fill: parent; onClicked: page.win.openSymbol(r.d.symbol) }
            Coin { id: rc; x: 12; anchors.verticalCenter: parent.verticalCenter; base: r.d.base }
            T { anchors { left: rc.right; leftMargin: 10 } y: 10; text: r.d.base + "  " + r.d.text; font.bold: true; color: r.d.waiting ? Theme.fg : Theme.fgDim }
            T { anchors { left: rc.right; leftMargin: 10 } y: 34; text: r.d.when + " · " + r.d.kind; font.pixelSize: 11; color: Theme.fgDim }
            IconButton { anchors { right: parent.right; rightMargin: 9; verticalCenter: parent.verticalCenter } icon: "delete"; color: "transparent"; onClicked: { Hub.alert("remove", String(r.d.id)); page.refresh() } }
        }
    }
}
