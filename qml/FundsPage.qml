// Fondos: real money. The account and its key, orders, and moving USDC.
// What it does is in funds.rs; here nothing is decided, only asked.
import QtQuick
import HyperV

Item {
    id: page
    required property var win
    property var d: JSON.parse(Funds.state())
    property string tab: "account"
    property string log0: ""
    // the order
    property string side: "long"
    property string type: "market"
    property string unit: "usd"
    property bool cross: true
    property int lev: 5
    property string editing: ""          // the position whose SL / TP is being changed
    readonly property var form: ({ coin: win.coin, side: side, type: type, unit: unit, cross: cross, lev: lev, sz: szF.text, px: pxF.text, sl: slF.text, tp: tpF.text })
    property var o: ({})
    function count() { if (visible) o = JSON.parse(Funds.draft(JSON.stringify(form))) }
    onFormChanged: count()
    function act(what, arg) { const e = Funds.act(what, JSON.stringify(arg === undefined ? null : arg)); if (e !== "") win.toast(e[0].toUpperCase() + e.slice(1)); return e === "" }
    function tone(t) { return t > 0 ? (t === 2 ? "#ffd166" : Theme.up) : t < 0 ? Theme.down : Theme.fg }
    function refresh() { d = JSON.parse(Funds.state()); count() }
    onVisibleChanged: { act("show", visible); if (visible) refresh() }
    Component.onCompleted: { for (const a of Qt.application.arguments) if (a.startsWith("--tab=")) tab = a.slice(6); else if (a.startsWith("--usd=")) szF.text = a.slice(6)
        if (Hub.setting("net") === "mainnet") act("net", "mainnet"); act("show", visible); refresh() }
    Connections { target: Funds; enabled: page.visible; function onRevChanged() { page.refresh() } }

    TextEdit { id: clip; visible: false }
    component Card: Rectangle {
        default property alias inside: c.data
        property alias gap: c.spacing
        width: parent ? parent.width : 0; height: visible ? c.implicitHeight + 28 : 0; radius: 22; color: Theme.card
        Column { id: c; x: 14; y: 14; width: parent.width - 28; spacing: 10 }
    }
    component Head: T { font.pixelSize: 16; font.bold: true }
    component Small: T { width: parent.width; wrapMode: Text.Wrap; font.pixelSize: 12; color: Theme.fgDim }
    component Pass: Field { icon: "lock"; color: Theme.high; input.echoMode: TextInput.Password; input.inputMethodHints: Qt.ImhSensitiveData | Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase }
    component Num: Field { color: Theme.high; input.inputMethodHints: Qt.ImhFormattedNumbersOnly }

    Row {
        id: head
        x: 12; y: 8; width: parent.width - 24; spacing: 8
        Seg { id: tabs; width: parent.width - 8 - netB.width; height: 44; radius: 22; value: page.tab; options: [["account", "Cuenta"], ["trade", "Operar"], ["move", "Mover"]]; onChosen: v => { page.tab = v; flick.contentY = 0 } }
        Rectangle {
            id: netB
            width: 104; height: 44; radius: 22; color: page.d.main ? "#ffd166" : Theme.card
            T { anchors.centerIn: parent; text: page.d.label; font.pixelSize: 14; font.bold: true; color: page.d.main ? "#000000" : Theme.fg }
            MouseArea { anchors.fill: parent; onClicked: { const n = page.d.main ? "testnet" : "mainnet"; if (page.act("net", n)) { Hub.setSetting("net", n); page.win.toast(n === "mainnet" ? "Mainnet: dinero real" : "Testnet: dinero de prueba") } } }
        }
    }
    // what is going on, or how the last thing ended
    Rectangle {
        id: line
        readonly property var l: page.d.log.length ? page.d.log[0] : null
        x: 12; y: 60; width: parent.width - 24; height: l || page.d.err || page.d.busy ? lt.implicitHeight + 16 : 0; visible: height > 0; radius: 16; color: Theme.card
        T { id: lt; x: 14; y: 8; width: parent.width - 28 - (page.d.busy ? 84 : 0); wrapMode: Text.Wrap; font.pixelSize: 12
            text: page.d.err ? "Sin datos: " + page.d.err : page.d.uri ? "Esperando a la wallet…" : line.l ? line.l[0] + "  " + line.l[1] : page.d.busy ? "Un momento…" : ""; color: page.d.err ? Theme.down : line.l && !page.d.uri ? page.tone(line.l[2]) : Theme.fg }
        T { visible: page.d.busy; anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter } text: "Cancelar"; font.pixelSize: 13; font.bold: true; color: Theme.accent
            MouseArea { anchors.fill: parent; anchors.margins: -10; onClicked: page.act("cancel") } }
    }
    Flickable {
        id: flick
        anchors { fill: parent; topMargin: line.visible ? line.y + line.height + 8 : 60; leftMargin: 12; rightMargin: 12 }
        clip: true; contentHeight: all.height + 20
        // the field in use, in sight over the keyboard
        readonly property Item focus1: page.win.activeFocusItem
        onFocus1Changed: seen.restart()
        onHeightChanged: seen.restart()
        Timer { id: seen; interval: 120; onTriggered: { const f = flick.focus1; if (!f || !page.visible) return; const p = f.mapToItem(all, 0, 0); if (p.y < 0 || p.y > all.height) return
            if (p.y + f.height + 20 > flick.contentY + flick.height) flick.contentY = p.y + f.height + 20 - flick.height; else if (p.y - 20 < flick.contentY) flick.contentY = Math.max(0, p.y - 20) } }
        Column {
            id: all
            width: Math.min(parent.width, 640); anchors.horizontalCenter: parent.horizontalCenter; spacing: 8

            // ── Account ─────────────────────────────────────────────────
            Grid {
                visible: page.tab === "account"; width: parent.width; columns: 3; spacing: 6
                Repeater {
                    model: page.d.stats
                    Rectangle { id: st; required property var modelData; width: (all.width - 12) / 3; height: 56; radius: 16; color: Theme.card
                        T { x: 12; y: 8; width: parent.width - 16; elide: Text.ElideRight; text: st.modelData[0]; font.pixelSize: 11; color: Theme.fgDim }
                        T { x: 12; y: 26; text: st.modelData[1]; font.pixelSize: 15; font.bold: true } }
                }
            }
            Card {
                visible: page.tab === "account"
                Item { width: parent.width; height: 44
                    Column { anchors.verticalCenter: parent.verticalCenter
                        Head { text: "Tu wallet" }
                        T { font.pixelSize: 12; color: Theme.fgDim; text: page.d.master ? page.d.master.addr + (page.d.master.name ? " · " + page.d.master.name : "") : "Sin conectar" } }
                    Btn { anchors.right: parent.right; visible: !!page.d.master; text: "Desconectar"; sure: "¿Seguro?"; onClicked: page.act("disconnect") }
                    Btn { anchors.right: parent.right; visible: !page.d.master && !page.d.uri; enabled: !page.d.busy; main: true; text: "Conectar"; onClicked: page.act("connect") } }
                Small { visible: !page.d.master && !page.d.uri; text: "Con WalletConnect. Solo hace falta para autorizar la clave, depositar, retirar y traspasar: cada cosa la firmas en tu wallet." }
                Rectangle {
                    visible: !!page.d.qr; anchors.horizontalCenter: parent.horizontalCenter; width: 280; height: 280; radius: 16; color: "#ffffff"
                    Canvas {
                        id: qr
                        anchors { fill: parent; margins: 14 }
                        readonly property var m: page.d.qr
                        onMChanged: requestPaint()
                        onPaint: { const c = getContext("2d"); c.reset(); if (!m) return; c.fillStyle = "#000000"; const s = width / m.length
                            for (let y = 0; y < m.length; y++) for (let x = 0; x < m.length; x++) if (m[y][x] === "1") c.fillRect(Math.floor(x * s), Math.floor(y * s), Math.ceil(s), Math.ceil(s)) }
                    }
                }
                Small { visible: !!page.d.uri; horizontalAlignment: Text.AlignHCenter; text: "Escanéalo con tu wallet, o copia el enlace y pégalo en ella si está en este teléfono." }
                Btn { visible: !!page.d.uri; width: parent.width; icon: "content_copy"; text: "Copiar enlace"; onClicked: { clip.text = page.d.uri; clip.selectAll(); clip.copy(); clip.text = ""; page.win.toast("Copiado") } }
            }
            Card {
                visible: page.tab === "account"
                Item { width: parent.width; height: 44
                    Column { anchors.verticalCenter: parent.verticalCenter
                        Head { text: "Clave de operar" }
                        T { font.pixelSize: 12; color: page.d.agent ? page.tone(page.d.agent.reg[1]) : Theme.fgDim; text: page.d.agent ? page.d.agent.addr + " · " + page.d.agent.reg[0] : "No hay ninguna" } }
                    Btn { anchors.right: parent.right; visible: !!page.d.agent && page.d.agent.open; icon: "lock"; text: "Cerrar"; onClicked: page.act("lock") } }
                Small { visible: !!page.d.agent && !!page.d.agent.life; color: page.d.agent && page.d.agent.life ? page.tone(page.d.agent.life[1] || 0) : Theme.fgDim; text: page.d.agent && page.d.agent.life ? page.d.agent.life[0] : "" }
                Small { visible: !page.d.agent; text: "Firma tus órdenes sin preguntar a la wallet cada vez. No puede retirar fondos. Se guarda cifrada con la contraseña que elijas." }
                Row { visible: !!page.d.agent && !page.d.agent.open; width: parent.width; spacing: 8
                    Pass { id: openP; width: parent.width - 108; hint: "Contraseña"; onDone: openB.clicked() }
                    Btn { id: openB; width: 100; main: true; text: "Abrir"; onClicked: { if (openP.text !== "" && page.act("unlock", { pass: openP.text })) openP.text = "" } } }
                Column { id: renew; visible: !page.d.agent || more.on; width: parent.width; spacing: 8
                    Seg { id: how; width: parent.width; color: Theme.high; value: "new"; options: [["new", "Autorizar una nueva"], ["import", "Importar una"]]; onChosen: v => value = v }
                    Small { visible: how.value === "import"; text: "Créala en " + page.d.web.replace("https://", "") + " y pega aquí su clave privada. Nunca pongas la de tu cuenta principal." }
                    Field { id: impA; visible: how.value === "import"; width: parent.width; color: Theme.high; icon: "account_balance_wallet"; hint: "Dirección de tu cuenta 0x…" }
                    Pass { id: impK; visible: how.value === "import"; width: parent.width; icon: "key"; hint: "Clave privada de API" }
                    Pass { id: newP; width: parent.width; hint: "Contraseña nueva, 6 o más" }
                    Pass { id: newQ; width: parent.width; hint: "Repítela" }
                    Btn { width: parent.width; main: true; enabled: !page.d.busy && (how.value === "import" || !!page.d.master); text: how.value === "import" ? "Guardar" : page.d.master ? "Autorizar en la wallet" : "Conecta antes tu wallet"
                        onClicked: { if (newP.text !== newQ.text) { page.win.toast("Las contraseñas no son iguales"); return }
                            if (page.act(how.value === "import" ? "import" : "authorize", { pass: newP.text, key: impK.text, master: impA.text })) { newP.text = newQ.text = impK.text = impA.text = ""; more.on = false } } }
                }
                Row { visible: !!page.d.agent; width: parent.width; spacing: 8
                    Btn { id: more; property bool on: false; width: (parent.width - 8) / 2; text: on ? "Dejarlo" : "Renovar"; onClicked: on = !on }
                    Btn { width: (parent.width - 8) / 2; text: "Borrar clave"; sure: "¿Borrarla?"; onClicked: page.act("forget") } }
            }
            Card {
                visible: page.tab === "account" && page.d.log.length > 1; gap: 4
                Head { text: "Lo último" }
                Repeater { model: page.d.log.slice(1, 9)
                    Small { required property var modelData; text: modelData[0] + "  " + modelData[1]; color: modelData[2] < 0 ? Theme.down : Theme.fgDim } }
            }

            // ── Trading ─────────────────────────────────────────────────
            Card {
                id: orderC
                visible: page.tab === "trade"; z: 2
                Item { width: parent.width; height: 44; z: 3
                    CoinPicker { win: page.win; width: 170 }
                    T { anchors { right: parent.right; verticalCenter: parent.verticalCenter } text: page.o.mid || ""; font.pixelSize: 20; font.bold: true } }
                Row { width: parent.width; spacing: 8
                    Repeater { model: [["long", "Largo", Theme.up], ["short", "Corto", Theme.down]]
                        Rectangle { id: sd; required property var modelData; readonly property bool on: page.side === modelData[0]; width: (orderC.width - 36) / 2; height: 46; radius: 23; color: on ? modelData[2] : Theme.high
                            T { anchors.centerIn: parent; text: sd.modelData[1]; font.bold: true; color: sd.on ? "#000000" : Theme.fgDim }
                            MouseArea { anchors.fill: parent; onClicked: page.side = sd.modelData[0] } } } }
                Row { width: parent.width; spacing: 8
                    Seg { width: (parent.width - 8) / 2; color: Theme.high; value: page.type; options: [["market", "Mercado"], ["limit", "Límite"]]; onChosen: v => page.type = v }
                    Seg { width: (parent.width - 8) / 2; color: Theme.high; value: page.cross ? "c" : "i"; options: [["c", "Cruzado"], ["i", "Aislado"]]; onChosen: v => page.cross = v === "c" } }
                Num { id: pxF; visible: page.type === "limit"; width: parent.width; icon: "sell"; hint: "Precio límite"; onVisibleChanged: if (!visible) text = "" }
                Row { width: parent.width; spacing: 8
                    Num { id: szF; width: parent.width - 158; icon: "payments"; hint: "Tamaño" }
                    Seg { width: 150; height: 44; radius: 22; color: Theme.high; value: page.unit; options: [["usd", "$"], ["coin", page.win.coin]]; onChosen: v => page.unit = v } }
                Item { width: parent.width; height: 44
                    T { height: parent.height; text: page.lev + "x"; font.bold: true; color: Theme.accent }
                    Item { id: sl; x: 52; width: parent.width - 52; height: parent.height
                        readonly property real max: Math.max(1, page.o.max || 50)
                        readonly property real k: max > 1 ? (Math.min(page.lev, max) - 1) / (max - 1) : 0
                        onMaxChanged: if (page.o.max && page.lev > max) page.lev = max
                        Rectangle { anchors.verticalCenter: parent.verticalCenter; width: parent.width; height: 8; radius: 4; color: Theme.highest }
                        Rectangle { anchors.verticalCenter: parent.verticalCenter; width: sl.k * (sl.width - 24) + 12; height: 8; radius: 4; color: Theme.accent }
                        Rectangle { anchors.verticalCenter: parent.verticalCenter; x: sl.k * (sl.width - 24); width: 24; height: 24; radius: 12; color: Theme.fg }
                        MouseArea { anchors.fill: parent; preventStealing: true; function to(m) { page.lev = Math.round(1 + Math.max(0, Math.min(1, (m.x - 12) / (sl.width - 24))) * (sl.max - 1)) } onPressed: m => to(m); onPositionChanged: m => to(m) } } }
                Row { width: parent.width; spacing: 8
                    Num { id: slF; width: (parent.width - 8) / 2; icon: "shield"; hint: "Stop loss" }
                    Num { id: tpF; width: (parent.width - 8) / 2; icon: "flag"; hint: "Take profit" } }
                Grid { visible: !page.o.err; width: parent.width; columns: 2; columnSpacing: 16; rowSpacing: 4
                    Repeater { model: [["Tamaño", page.o.size], ["Valor", page.o.ntl], ["Margen", page.o.margin], ["Liquidación ≈", page.o.liq], ["Precio", page.o.limit ? page.o.px : "≈ " + page.o.px], ["Apalancamiento", page.o.lev]]
                        Item { id: fi; required property var modelData; width: (orderC.width - 44) / 2; height: 22
                            T { text: fi.modelData[0]; font.pixelSize: 12; color: Theme.fgDim }
                            T { anchors.right: parent.right; text: fi.modelData[1] || ""; font.pixelSize: 12; font.bold: true } } } }
                Small { visible: !!page.o.warn; text: page.o.warn || ""; color: "#ffd166" }
                Small { visible: !!page.o.err && szF.text !== ""; text: page.o.err || ""; color: "#ffd166" }
                Small { visible: page.d.block !== ""; text: "No se puede abrir: " + page.d.block; color: "#ffd166" }
                Field { id: phrase; visible: page.d.main; width: parent.width; color: Theme.high; icon: "edit"; hint: "Dinero real: escribe CONFIRMO" }
                Btn { width: parent.width; height: 50; radius: 25; main: true; color: page.side === "long" ? Theme.up : Theme.down
                    enabled: !page.d.busy && !page.o.err && page.d.block === "" && (!page.d.main || phrase.text.trim() === "CONFIRMO")
                    text: (page.side === "long" ? "Abrir largo" : "Abrir corto") + " en " + page.d.label
                    onClicked: if (page.act("order", Object.assign({ confirm: phrase.text }, page.form))) { szF.text = ""; phrase.text = "" } }
            }
            Head { visible: page.tab === "trade"; topPadding: 8; leftPadding: 4; text: "Posiciones" }
            T { visible: page.tab === "trade" && page.d.pos.length === 0; leftPadding: 4; font.pixelSize: 13; color: Theme.fgDim; text: page.d.user ? "Ninguna abierta" : "Conecta tu wallet o importa una clave" }
            Repeater {
                model: page.d.pos.length
                Card {
                    id: po
                    required property int index
                    readonly property var r: page.d.pos[index] || ({ n: "", lev: "", pnl: ["", 0], roe: ["", 0], size: "", v: "", sl: "", tp: "", in: "", mark: "", liq: "", margin: "" })
                    visible: page.tab === "trade"
                    Item { width: parent.width; height: 44
                        Column { Row { spacing: 7
                                T { text: po.r.n; font.bold: true }
                                T { text: (po.r.long ? "Largo " : "Corto ") + po.r.lev; font.pixelSize: 12; height: parent.height; color: po.r.long ? Theme.up : Theme.down } }
                            T { text: po.r.v + " · " + po.r.size + " · margen " + po.r.margin; font.pixelSize: 12; color: Theme.fgDim } }
                        Two { anchors.right: parent.right; width: 130; a: po.r.pnl; b: po.r.roe } }
                    Small { text: "Entrada " + po.r.in + " · ahora " + po.r.mark + " · liq. " + po.r.liq + "\nSL " + (po.r.sl || "sin poner") + " · TP " + (po.r.tp || "sin poner") }
                    Row { visible: page.editing === po.r.n; width: parent.width; spacing: 8
                        Num { id: eS; width: (parent.width - 8) / 2; icon: "shield"; hint: "Stop loss" }
                        Num { id: eT; width: (parent.width - 8) / 2; icon: "flag"; hint: "Take profit" } }
                    Row { width: parent.width; spacing: 8
                        Btn { width: (parent.width - 8) / 2; text: page.editing === po.r.n ? "Guardar SL/TP" : "SL / TP"; main: page.editing === po.r.n; enabled: !page.d.busy
                            onClicked: { if (page.editing !== po.r.n) { page.editing = po.r.n; eS.text = po.r.sl.replace(".", ","); eT.text = po.r.tp.replace(".", ",") } else if (page.act("protect", { coin: po.r.n, sl: eS.text, tp: eT.text })) page.editing = "" } }
                        Btn { width: (parent.width - 8) / 2; enabled: !page.d.busy; text: page.editing === po.r.n ? "Dejarlo" : "Cerrar a mercado"; sure: page.editing === po.r.n ? "" : "¿Cerrarla?"
                            onClicked: if (page.editing === po.r.n) page.editing = ""; else page.act("close", { coin: po.r.n }) } }
                }
            }
            Head { visible: page.tab === "trade" && page.d.orders.length > 0; topPadding: 8; leftPadding: 4; text: "Órdenes" }
            Repeater {
                model: page.d.orders.length
                Rectangle {
                    id: ord
                    required property int index
                    readonly property var r: page.d.orders[index] || ({ n: "", kind: "", px: "", sz: "", t: "" })
                    visible: page.tab === "trade"; width: all.width; height: 60; radius: 18; color: Theme.card
                    T { x: 14; y: 10; text: ord.r.n + "  " + ord.r.kind; font.pixelSize: 14; font.bold: true }
                    T { x: 14; y: 32; text: (ord.r.buy ? "Compra " : "Venta ") + ord.r.sz + " a " + ord.r.px + " · " + ord.r.t; font.pixelSize: 12; color: ord.r.buy ? Theme.up : Theme.down }
                    Btn { anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter } enabled: !page.d.busy; text: "Cancelar"; sure: "¿Seguro?"; onClicked: page.act("cancelOrder", { coin: ord.r.n, oid: ord.r.oid }) }
                }
            }

            // ── Moving USDC ─────────────────────────────────────────────
            Card {
                visible: page.tab === "move"
                Small { visible: !page.d.master; color: "#ffd166"; text: "Conecta antes tu wallet, en Cuenta: todo esto lo firma ella." }
                Grid { width: parent.width; columns: 2; spacing: 8
                    Repeater { model: [["deposit", "Depositar"], ["withdraw", "Retirar"], ["toPerp", "Spot a perpetuos"], ["toSpot", "Perpetuos a spot"]].filter(m => (m[0] !== "deposit" || page.d.canDeposit) && (!page.d.unified || !m[0].startsWith("to")))
                        Btn { required property var modelData; width: (all.width - 36) / 2; main: mv.what === modelData[0]; text: modelData[1]; onClicked: { mv.what = modelData[0]; amount.text = "" } } } }
                Item { id: mv; property string what: "withdraw"; width: 1; height: 0 }
                Row { width: parent.width; spacing: 8
                    Num { id: amount; width: parent.width - 98; icon: "payments"; hint: "USDC" }
                    Btn { width: 90; text: "Todo"; onClicked: { const m = page.d.limits[mv.what]; if (m) amount.text = (Math.floor(m * 100) / 100).toFixed(2).replace(".", ",") } } }
                Small { text: ({ deposit: "De tu wallet en Arbitrum a Hyperliquid. Mínimo 5 USDC: menos se pierde. Hace falta algo de ETH en Arbitrum para el gas.", withdraw: "De Hyperliquid a tu wallet en Arbitrum. Cuesta 1 USDC y tarda unos 5 minutos.", toPerp: "Dentro de Hyperliquid, sin coste.", toSpot: "Dentro de Hyperliquid, sin coste." })[mv.what] }
                Small { visible: page.d.unified === true; text: "Tu cuenta es unificada: spot y perpetuos comparten saldo, no hay que traspasar." }
                Btn { width: parent.width; height: 50; radius: 25; main: true; enabled: !page.d.busy && !!page.d.master && amount.text !== ""; text: "Firmar en la wallet"; onClicked: if (page.act(mv.what, { amount: amount.text })) amount.text = "" }
            }
        }
    }
}
