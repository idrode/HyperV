// My indicators: the list of scripts (Rhai) and the editor. What is written is
// run on the bars now (`chart.trial`), and saved by itself.
import QtQuick
import HyperV

Item {
    id: sh
    property bool open: false
    required property var win
    required property var chart
    property int editing: -1                // index in win.scripts; -1: the list
    property var params: ({})               // values of the inputs the user has changed
    property var result: ({})
    readonly property var examples: JSON.parse(chart.examples())
    visible: open
    onOpenChanged: if (!open) editing = -1

    function back() {
        if (editing >= 0) { save(); editing = -1 } else open = false
    }
    function add(name, code) {
        const s = { id: Date.now().toString(36), name: name, code: code, params: {}, on: true }
        win.saveScripts(win.scripts.concat([s]))
        edit(win.scripts.length - 1)
    }
    function edit(i) {
        editing = i
        params = Object.assign({}, win.scripts[i].params || {})
        nameField.text = win.scripts[i].name
        code.text = win.scripts[i].code
        run()
    }
    function save() {
        if (editing < 0 || editing >= win.scripts.length) return
        const l = win.scripts.slice()
        l[editing] = Object.assign({}, l[editing], { name: nameField.text.trim() || "Sin nombre", code: code.text, params: params })
        win.saveScripts(l)
    }
    function run() { result = JSON.parse(chart.trial(code.text, JSON.stringify(params))) }
    function remove() {
        const l = win.scripts.slice(); l.splice(editing, 1)
        editing = -1; win.saveScripts(l)
    }

    Rectangle { anchors.fill: parent; color: Theme.bg }
    MouseArea { anchors.fill: parent }

    // ── Header ──────────────────────────────────────────────────────────
    Item {
        id: head
        width: parent.width; height: 60
        Rectangle {
            x: 8; y: 8; width: 44; height: 44; radius: 22; color: tapBack.pressed ? Theme.highest : Theme.high
            Sym { anchors.centerIn: parent; text: "arrow_back" }
            MouseArea { id: tapBack; anchors.fill: parent; onClicked: sh.back() }
        }
        T { x: 64; height: parent.height; text: sh.editing >= 0 ? "Editar indicador" : "Mis indicadores"; font.pixelSize: 19; font.bold: true }
        T {
            visible: sh.editing >= 0; anchors { right: parent.right; rightMargin: 16 } height: parent.height
            text: "Guardado"; font.pixelSize: 12; color: Theme.fgDim
        }
    }

    // ── The list ────────────────────────────────────────────────────────
    Flickable {
        visible: sh.editing < 0
        anchors { fill: parent; topMargin: head.height }
        contentHeight: list.height + 40; clip: true; boundsBehavior: Flickable.StopAtBounds
        Column {
            id: list
            x: 16; width: parent.width - 32; spacing: 6
            Repeater {
                model: sh.win.scripts
                delegate: Rectangle {
                    id: row
                    required property var modelData
                    required property int index
                    width: list.width; height: 62; radius: 20
                    color: tapRow.pressed ? Theme.high : Theme.card
                    MouseArea { id: tapRow; anchors.fill: parent; onClicked: sh.edit(row.index) }
                    Column {
                        anchors { left: parent.left; leftMargin: 16; right: sw.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
                        T { width: parent.width; text: row.modelData.name; font.pixelSize: 16; elide: Text.ElideRight }
                        T { text: row.modelData.on ? "En el gráfico · toca para editar" : "Apagado · toca para editar"; font.pixelSize: 12; color: Theme.fgDim }
                    }
                    Rectangle {
                        id: sw
                        anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
                        width: 54; height: 32; radius: 16
                        color: row.modelData.on ? Theme.up : Theme.highest
                        Rectangle { x: row.modelData.on ? 26 : 4; y: 4; width: 24; height: 24; radius: 12; color: row.modelData.on ? "#000000" : Theme.fgDim; Behavior on x { NumberAnimation { duration: 140 } } }
                        MouseArea {
                            anchors { fill: parent; margins: -8 }
                            onClicked: { const l = sh.win.scripts.slice(); l[row.index] = Object.assign({}, l[row.index], { on: !l[row.index].on }); sh.win.saveScripts(l) }
                        }
                    }
                }
            }
            T {
                visible: sh.win.scripts.length === 0; width: list.width; wrapMode: Text.Wrap; color: Theme.fgDim; font.pixelSize: 14
                text: "Aún no tienes ninguno. Escríbelo en Rhai, con series como close o high, y sma(), ema(), rsi(), plot()… Empieza por un ejemplo:"
            }
            T { text: "Crear uno nuevo: en blanco o desde un ejemplo"; font.pixelSize: 13; color: Theme.fgDim; topPadding: 10; leftPadding: 6 }
            Flow {
                width: list.width; spacing: 6
                Rectangle {
                    width: lab2.width + 28; height: 38; radius: 19; color: Theme.up
                    T { id: lab2; anchors.centerIn: parent; text: "+ En blanco"; font.pixelSize: 14; font.bold: true; color: "#000000" }
                    MouseArea { id: tapEmpty; anchors.fill: parent; onClicked: sh.add("Mi indicador", "indicator(\"Mi indicador\", false);\nplot(rsi(close, 14), \"RSI\", \"#9575cd\");\n") }
                }
                Repeater {
                    model: sh.examples
                    delegate: Rectangle {
                        required property var modelData
                        width: lab.width + 28; height: 38; radius: 19; color: tapNew.pressed ? Theme.highest : Theme.high
                        T { id: lab; anchors.centerIn: parent; text: parent.modelData[0]; font.pixelSize: 14 }
                        MouseArea { id: tapNew; anchors.fill: parent; onClicked: sh.add(parent.modelData[0], parent.modelData[1]) }
                    }
                }
            }
        }
    }

    // ── The editor ──────────────────────────────────────────────────────
    Column {
        visible: sh.editing >= 0
        anchors { fill: parent; topMargin: head.height; leftMargin: 12; rightMargin: 12; bottomMargin: 10 }
        spacing: 8
        Field { id: nameField; width: parent.width; icon: "edit"; hint: "Nombre"; onTextChanged: if (sh.editing >= 0) autosave.restart() }
        Rectangle {
            width: parent.width; height: Math.max(120, parent.height - nameField.height - status.height - inputs.height - del.height - 4 * 8)
            radius: 16; color: Theme.card; clip: true
            Flickable {
                id: fl
                anchors { fill: parent; margins: 10 }
                contentWidth: Math.max(width, code.paintedWidth + 20); contentHeight: Math.max(height, code.paintedHeight + 20)
                clip: true; boundsBehavior: Flickable.StopAtBounds
                function seen() {
                    const r = code.cursorRectangle
                    if (r.y < contentY) contentY = r.y
                    else if (r.y + r.height > contentY + height) contentY = r.y + r.height - height
                    if (r.x < contentX) contentX = r.x
                    else if (r.x + 10 > contentX + width) contentX = r.x + 10 - width
                }
                TextEdit {
                    id: code
                    width: Math.max(fl.width, paintedWidth + 20); height: Math.max(fl.height, paintedHeight + 20)
                    font.family: Theme.font; font.pixelSize: 13; color: Theme.fg; selectionColor: Theme.up; selectedTextColor: "#000000"
                    wrapMode: TextEdit.NoWrap; selectByMouse: true
                    inputMethodHints: Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase | Qt.ImhMultiLine
                    onCursorRectangleChanged: fl.seen()
                    onTextChanged: if (sh.editing >= 0) autosave.restart()
                }
            }
        }
        Item {
            id: status
            width: parent.width; height: msg.implicitHeight + 6
            T {
                id: msg
                width: parent.width; wrapMode: Text.Wrap; font.pixelSize: 12; maximumLineCount: 5; elide: Text.ElideRight
                color: sh.result.error ? Theme.down : Theme.up
                text: sh.result.error ? sh.result.error : (sh.result.name || "") + " · " + (sh.result.overlay ? "sobre el precio" : "en su panel") + " · " + (sh.result.plots || 0) + " líneas" + (sh.result.log ? "\n" + sh.result.log : "")
            }
        }
        Flow {
            id: inputs
            width: parent.width; spacing: 8
            Repeater {
                model: sh.result.inputs || []
                delegate: Rectangle {
                    required property var modelData
                    height: 38; width: lab3.width + val.width + 28; radius: 19; color: Theme.card
                    T { id: lab3; x: 12; height: parent.height; text: parent.modelData[0]; font.pixelSize: 13; color: Theme.fgDim }
                    TextInput {
                        id: val
                        x: lab3.width + 20; height: parent.height; width: Math.max(40, contentWidth + 8)
                        verticalAlignment: TextInput.AlignVCenter
                        font.family: Theme.font; font.pixelSize: 14; color: Theme.fg
                        inputMethodHints: Qt.ImhFormattedNumbersOnly
                        text: String(parent.modelData[1])
                        onEditingFinished: { const v = parseFloat(text.replace(",", ".")); if (isFinite(v)) { sh.params[parent.modelData[0]] = v; autosave.restart() } focus = false }
                    }
                }
            }
        }
        Btn { id: del; icon: "delete"; text: "Borrar este indicador"; sure: "¿Seguro? Toca otra vez"; onClicked: sh.remove() }
    }
    // saves and runs a moment after the last key
    Timer { id: autosave; interval: 600; onTriggered: { sh.run(); sh.save() } }
}
