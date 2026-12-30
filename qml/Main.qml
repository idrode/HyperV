// hyperV, native. The chart, the list and Hyperliquid's views (Market).
import QtQuick
import QtQuick.Window
import HyperV

Window {
    id: win
    width: 558; height: 1130
    visible: true
    color: Theme.bg
    title: "hyperV"

    property string symbol: Hub.setting("symbol") || "BINANCE:BTCUSDT"
    property string tf: Hub.setting("tf") || "1h"
    property var shown: ({ volume: Hub.setting("volume") !== "0", rsi: Hub.setting("rsi") !== "0", liq: Hub.setting("liq") === "1",
        oi: Hub.setting("oi") === "1", delta: Hub.setting("delta") === "1", foot: Hub.setting("foot") === "1",
        rsi14: Hub.setting("rsi14") === "1", bb: Hub.setting("bb") === "1", adx: Hub.setting("adx") === "1", cvdd: Hub.setting("cvdd") === "1" })
    // the indicators with parameters: key of `shown` → what Chart.indicators reads
    // the user's indicators (Rhai): [{id, name, code, params, on}]
    property var scripts: JSON.parse(Hub.setting("scripts") || "[]")
    function saveScripts(list) { scripts = list; Hub.setSetting("scripts", JSON.stringify(list)); applyShown() }
    readonly property var specs: ({ rsi14: "rsi:14", bb: "bb:20:2", adx: "adx:14", cvdd: "cvdd" })
    property string footMode: Hub.setting("footMode") || "bidask"
    readonly property var prices: JSON.parse(Hub.prices)
    readonly property var saved: JSON.parse(Hub.list)
    property string view: "chart"
    readonly property bool onList: view === "list"
    readonly property bool upright: width <= height
    // of the Hyperliquid views
    property string coin: Hub.setting("coin") || "BTC"
    property string interval: "1h"
    property string account: ""
    property var before: []              // accounts seen before this one
    property var accounts: JSON.parse(Hub.setting("accounts") || "[]")
    function go(v) { if (view === "list" && v !== "list") listPage.clear(); view = v; Market.act("show", v) }
    function openCoin(n) { openSymbol("HYPERLIQUID:" + n) }
    function chooseCoin(n) { coin = n; Hub.setSetting("coin", n); Market.act("select", n) }
    function setInterval(i) { interval = i; Market.act("interval", i) }
    function setServer(u) {
        u = u.trim().replace(/\/+$/, ""); if (u !== "" && !/^https?:\/\//.test(u)) u = "http://" + u
        Hub.setSetting("server", u); Market.act("server", u)
        chartPage.chart.pause(); chartPage.chart.resume()
    }
    function follow(a, back) {
        a = a.toLowerCase()
        if (!back && account !== "" && account !== a) before = before.concat([account])
        account = a; Market.act("follow", a); go("wallet")
    }
    function followBack() { const a = before[before.length - 1]; before = before.slice(0, -1); follow(a, true) }
    function keepAccount(a) {
        accounts = accounts.indexOf(a) >= 0 ? accounts.filter(x => x !== a) : [a].concat(accounts).slice(0, 12)
        Hub.setSetting("accounts", JSON.stringify(accounts))
    }
    // the pair shown in the phone's island (Crypto.qml reads it from the settings)
    property string island: Hub.setting("island")
    function pinIsland() { island = island === symbol ? "" : symbol; Hub.setSetting("island", island) }
    // logarithmic prices (bars of a day or more): as chosen, or with CVDD while nothing is
    property string logSet: Hub.setting("log")
    readonly property bool log: logSet !== "" ? logSet === "1" : shown.cvdd === true
    onLogChanged: chartPage.chart.setLog(log)
    function toggleLog() { logSet = log ? "0" : "1"; Hub.setSetting("log", logSet) }
    function alertsChanged() { chartPage.chart.marks(JSON.parse(Hub.alert("list", "")).filter(a => a.waiting && a.symbol === symbol).map(a => a.raw).join(",")) }
    function toast(t) { note.text = t; noteOut.restart() }

    function market() { alertsChanged(); chartPage.chart.open(symbol, tf); Hub.follow(symbol); Hub.setSetting("symbol", symbol); Hub.setSetting("tf", tf) }
    function openSymbol(s) { symbol = s; market(); showChart() }
    function setTf(t) { tf = t; market() }
    function showList() { go("list") }
    function showChart() { go("chart") }
    function toggleIndicator(k) {
        const s = Object.assign({}, shown); s[k] = !s[k]; shown = s
        Hub.setSetting(k, s[k] ? "1" : "0"); applyShown()
    }
    function applyShown() { chartPage.chart.show(shown.volume, shown.rsi, shown.liq, shown.oi, shown.delta); const mine = scripts.filter(s => s.on); chartPage.chart.setScripts(JSON.stringify(mine.map(s => ({ id: s.id, code: s.code, params: s.params || {} }))));
        chartPage.chart.indicators(Object.keys(specs).filter(k => shown[k]).map(k => specs[k]).concat(mine.map(s => "s:" + s.id)).join(",")); chartPage.chart.footprint(shown.foot ? footMode : "") }
    function setFootMode(m) { footMode = m; Hub.setSetting("footMode", m); applyShown() }

    Component.onCompleted: {
        for (const a of Qt.application.arguments) {      // for tests without a finger
            if (a.startsWith("--symbol=")) symbol = a.slice(9)
            else if (a.startsWith("--tf=")) tf = a.slice(5)
            else if (a === "--all") shown = { volume: true, rsi: true, liq: true }
            else if (a.startsWith("--ind=")) { const s = {}; a.slice(6).split(",").forEach(k => s[k] = true); shown = s }
            else if (a.startsWith("--foot=")) footMode = a.slice(7)
            else if (a === "--list") view = "list"
            else if (a.startsWith("--view=")) view = a.slice(7)
            else if (a.startsWith("--account=")) account = a.slice(10)
            else if (a.startsWith("--search=")) { view = "list"; searchLater.text = a.slice(9); searchLater.start() }
            else if (a === "--sheet") chartPage.sheetOpen = true
            else if (a.startsWith("--menu=")) chartPage.menu = a.slice(7)
            else if (a.startsWith("--scripts=")) scriptsLater.idx = +a.slice(10)
            else if (a.startsWith("--size=")) { win.width = +a.slice(7).split("x")[0]; win.height = +a.split("x")[1] }
            else if (a.startsWith("--every=")) shots.interval = +a.slice(8)
            else if (a.startsWith("--steps=")) shots.steps = a.slice(8).split(",")
            else if (a.startsWith("--shots=")) shots.dir = a.slice(8)
            else if (a === "--cross") crossLater.start()
            else if (a === "--bench") bench.start()
        }
        Market.act("server", Hub.setting("server")); chartPage.chart.setLog(log); applyShown(); market()
        Market.act("select", coin); if (account) Market.act("follow", account)
        Market.act("show", view); Market.act("start", "")
        if (shots.dir) shots.start()
        if (Qt.application.arguments.indexOf("--new") < 0) Hub.listen()
    }
    Connections {
        target: Hub
        function onRequestChanged() {
            const s = Hub.request.slice(Hub.request.indexOf(" ") + 1)
            if (/^(BINANCE|HYPERLIQUID):[\w.:-]+$/.test(s)) win.openSymbol(s)
        }
    }

    Item {
        id: pages
        readonly property var app: win     // inside a Component, `win: win` would be the page's own
        x: win.upright ? 0 : nav.width
        width: win.width - x; height: win.height - (win.upright ? nav.height : 0)
        ChartPage { id: chartPage; win: win; anchors.fill: parent; visible: win.view === "chart" }
        ListPage { id: listPage; win: win; anchors.fill: parent; visible: win.view === "list" }
        // the others are made the first time they are seen
        Repeater {
            model: [["ranking", rankingC], ["map", mapC], ["liq", liqC], ["flow", flowC], ["whales", whalesC], ["wallet", walletC], ["funds", fundsC], ["alerts", alertsC]]
            Loader {
                required property var modelData
                readonly property bool here: win.view === modelData[0]
                onHereChanged: if (here) active = true
                active: false; Component.onCompleted: if (here) active = true
                anchors.fill: parent; visible: here
                sourceComponent: modelData[1]
            }
        }
        Component { id: rankingC; RankingPage { win: pages.app } }
        Component { id: mapC; MapPage { win: pages.app } }
        Component { id: liqC; LiqPage { win: pages.app } }
        Component { id: flowC; FlowPage { win: pages.app } }
        Component { id: whalesC; WhalesPage { win: pages.app } }
        Component { id: fundsC; FundsPage { win: pages.app } }
        Component { id: alertsC; AlertsPage { win: pages.app } }
        Component { id: walletC; WalletPage { win: pages.app } }
    }
    MoreSheet { anchors.fill: pages; win: win; nav: nav }
    NavBar {
        id: nav
        win: win; upright: win.upright
        width: upright ? win.width : 72 + Theme.edge + 6; height: upright ? 62 + Theme.edge + 6 : win.height
        y: win.height - height
    }
    Rectangle {
        anchors.horizontalCenter: pages.horizontalCenter
        y: pages.height - 70; width: Math.min(pages.width - 40, note.implicitWidth + 36); height: 44; radius: 22; color: Theme.fg
        opacity: noteOut.running ? 1 : 0; visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: 160 } }
        T { id: note; anchors.centerIn: parent; color: "#000000"; font.pixelSize: 14 }
        Timer { id: noteOut; interval: 2600 }
    }
    // the shell's back gesture sends XF86Back
    Shortcut {
        sequences: ["Back", "Esc"]
        onActivated: {
            if (nav.more) nav.more = false
            else if (chartPage.scriptsOpen) chartPage.scriptsBack()
            else if (chartPage.sheetOpen) chartPage.sheetOpen = false
            else if (win.view === "chart" && chartPage.menu !== "") chartPage.menu = ""
            else if (win.view === "wallet" && win.before.length) win.followBack()
            else if (win.onList && listPage.searching) listPage.clear()
            else if (win.view !== "chart") win.showChart()
            else if (chartPage.chart.crosshair) chartPage.chart.clearCross()
        }
    }

    // the countdown; and out of sight for 20 s, no network. With the screen
    // off, at once: what arrives would wake the phone from its sleep.
    Timer {
        property int hidden: 0
        property int turns: 0
        interval: 1000; running: true; repeat: true
        onTriggered: {
            const lit = Hub.screenOn()
            if (lit && chartPage.chart.isOnScreen()) {
                if (hidden >= 20) { console.log("hyperv: a la vista: datos en marcha"); chartPage.chart.resume(); Hub.resume(); Market.act("start", ""); if (win.view === "funds") Funds.act("show", "true"); win.alertsChanged() }
                hidden = 0
                if (win.view === "chart") { chartPage.chart.tick(); if (++turns % 10 === 0) win.alertsChanged() }
            } else if (hidden < 20 && (hidden = lit ? hidden + 1 : 20) === 20) { console.log("hyperv: fuera de la vista: datos en pausa"); chartPage.chart.pause(); Market.act("pause", ""); Funds.act("pause", ""); Hub.pause() }
        }
    }

    // --shots=DIR: goes through the views (--steps=a,b) and saves a picture of each
    Timer {
        id: shots
        property string dir
        property var steps: ["chart", "list", "ranking", "map", "liq", "flow", "whales", "wallet", "funds", "alerts", "more"]
        property int i: -1
        interval: 5000; repeat: true
        function next() { i++; if (i >= steps.length) { Qt.quit(); return } if (steps[i] === "more") nav.more = true; else win.go(steps[i]) }
        onTriggered: win.contentItem.grabToImage(r => { r.saveToFile(dir + "/" + steps[i] + ".png"); next() })
        onRunningChanged: if (running) next()
    }
    Timer { id: scriptsLater; property int idx: -2; running: idx > -2; interval: 4000; onTriggered: chartPage.showScripts(idx) }
    Timer { id: searchLater; property string text; interval: 500; onTriggered: listPage.type(text) }
    Timer { id: crossLater; interval: 6000; onTriggered: chartPage.chart.cross(win.width * 0.55, win.height * 0.35) }
    // --bench: after 8 s moves and zooms alone for 6 s and prints the frame times
    Timer { id: bench; interval: 8000; onTriggered: run.start() }
    FrameAnimation {
        id: run
        property var times: []
        onTriggered: {
            if (currentFrame > 2) times.push(frameTime * 1000)
            chartPage.chart.pan(Math.sin(elapsedTime * 1.5) * 14, 0)
            if (elapsedTime > 3) chartPage.chart.zoom(1 + Math.sin(elapsedTime * 3) * 0.02, win.width / 2)
            if (elapsedTime > 6) {
                stop()
                const t = times.slice().sort((a, b) => a - b), q = p => t[Math.floor((t.length - 1) * p)].toFixed(1)
                console.log("bench: " + (t.length / 6).toFixed(0) + " fps; ms por cuadro: mediana " + q(0.5) + ", p95 " + q(0.95) + ", p99 " + q(0.99) + ", max " + q(1))
                Qt.quit()
            }
        }
    }
}
