pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Item {
    id: root

    property var loginService: sddm
    property var sessionSource: sessionModel
    property var userSource: userModel
    property var themeConfig: config

    property string mode: ""
    property bool signingIn: false
    property string message: ""
    property date now: new Date()
    property bool revealed: false

    readonly property bool consoleMode: mode === "console"
    readonly property bool choosing: mode === ""
    readonly property bool compact: width < 1080
    readonly property real gutter: Math.max(26, Math.min(108, width * 0.062))
    readonly property color accent: mode === "desktop" ? "#c5d9ed" : "#a7cbff"
    readonly property color ink: "#f3f6ff"
    readonly property color muted: "#c0cbe0"
    readonly property string desktopSession: themeConfig.stringValue("DesktopSession") || "hyprland.desktop"

    function openSignIn(destination) {
        mode = destination;
        password.clear();
        message = "";
        if (!account.text && users.count === 1) {
            const onlyUser = users.itemAt(0) as AccountEntry;
            if (onlyUser)
                account.text = onlyUser.name;
        }
        Qt.callLater(() => {
            if (mode === destination)
                (account.text.trim().length ? password : account).forceActiveFocus(Qt.TabFocusReason);
        });
    }

    function goBack() {
        if (signingIn)
            return;
        const previous = mode === "console" ? consoleChoice : desktopChoice;
        password.clear();
        message = "";
        mode = "";
        Qt.callLater(() => previous.forceActiveFocus(Qt.TabFocusReason));
    }

    function signIn() {
        const username = account.text.trim();
        if (choosing || signingIn || !username || !password.length)
            return;

        const target = consoleMode ? "consoleplus.desktop" : desktopSession;
        let sessionIndex = -1;
        for (let i = 0; i < sessions.count; i++) {
            const entry = sessions.itemAt(i) as SessionEntry;
            if (entry && entry.file.split("/").pop() === target) {
                sessionIndex = i;
                break;
            }
        }
        if (sessionIndex < 0) {
            password.clear();
            message = consoleMode ? "Console+ is unavailable. Choose Desktop to sign in."
                                  : "The desktop session is unavailable.";
            return;
        }

        message = "";
        signingIn = true;
        loginService.login(username, password.text, sessionIndex);
        password.clear();
    }

    Repeater {
        id: sessions
        model: root.sessionSource
        delegate: SessionEntry {}
    }

    Repeater {
        id: users
        model: root.userSource
        delegate: AccountEntry {}
    }

    component SessionEntry: Item {
        required property string file
        visible: false
    }

    component AccountEntry: Item {
        required property string name
        visible: false
    }

    Connections {
        target: root.loginService
        function onLoginFailed() {
            root.signingIn = false;
            root.message = "Sign-in failed. Check your username and password.";
            Qt.callLater(() => password.forceActiveFocus(Qt.TabFocusReason));
        }
        function onLoginSucceeded() {
            root.message = root.consoleMode ? "Opening Console+…" : "Opening Desktop…";
        }
    }

    Timer {
        interval: 1000
        repeat: true
        running: true
        onTriggered: root.now = new Date()
    }

    Atmosphere {
        anchors.fill: parent
        mode: root.mode
    }

    Item {
        anchors.fill: parent
        opacity: root.revealed ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: 750; easing.type: Easing.OutCubic } }

        RowLayout {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: root.gutter

            // The Console+ mark (see src/lib/graphics/brandMark.ts).
            Canvas {
                Layout.preferredWidth: 30
                Layout.preferredHeight: 30
                Layout.rightMargin: 4
                Accessible.ignored: true
                onPaint: {
                    const ctx = getContext("2d");
                    ctx.reset();
                    ctx.scale(width / 100, height / 100);
                    ctx.strokeStyle = root.ink;
                    ctx.lineCap = "round";
                    ctx.lineWidth = 11;
                    ctx.beginPath();
                    ctx.arc(44, 50, 32, Math.PI / 4, 7 * Math.PI / 4, false);
                    ctx.stroke();
                    ctx.lineWidth = 9;
                    ctx.beginPath();
                    ctx.moveTo(76, 37); ctx.lineTo(76, 63);
                    ctx.moveTo(63, 50); ctx.lineTo(89, 50);
                    ctx.stroke();
                }
            }

            Text {
                text: "Console+"
                color: root.ink
                font.pixelSize: 23
                font.weight: Font.DemiBold
                font.letterSpacing: -0.55
            }

            Item { Layout.fillWidth: true }

            Column {
                spacing: 3
                Text {
                    anchors.right: parent.right
                    text: Qt.formatTime(root.now, "h:mm AP")
                    color: root.ink
                    font.pixelSize: 21
                }
                Text {
                    anchors.right: parent.right
                    text: Qt.formatDate(root.now, "ddd, d MMM")
                    color: root.muted
                    font.pixelSize: 14
                }
            }
        }

        ColumnLayout {
            id: chooser
            anchors.left: parent.left
            anchors.leftMargin: root.gutter
            anchors.verticalCenter: parent.verticalCenter
            anchors.verticalCenterOffset: 36
            width: Math.min(parent.width - 2 * root.gutter, 1000)
            spacing: 24
            visible: root.choosing || opacity > 0.01
            enabled: root.choosing
            opacity: root.choosing ? 1 : 0

            Behavior on opacity { NumberAnimation { duration: 380; easing.type: Easing.InOutCubic } }
            transform: Translate {
                y: root.choosing && root.revealed ? 0 : 28
                Behavior on y { NumberAnimation { duration: 560; easing.type: Easing.OutCubic } }
            }

            Text {
                text: "Choose how to start"
                color: root.ink
                font.pixelSize: root.compact ? 43 : 67
                font.weight: Font.Medium
                font.letterSpacing: root.compact ? -1.5 : -3
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }

            GridLayout {
                columns: width < 660 ? 1 : 2
                columnSpacing: 18
                rowSpacing: 12
                Layout.topMargin: root.compact ? 6 : 15
                Layout.fillWidth: true
                uniformCellWidths: true

                Destination {
                    id: desktopChoice
                    text: "Desktop"
                    description: "Sign in to your Linux desktop"
                    consoleChoiceCard: false
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    KeyNavigation.right: consoleChoice
                    KeyNavigation.down: consoleChoice
                    onClicked: root.openSignIn("desktop")
                }

                Destination {
                    id: consoleChoice
                    text: "Console+"
                    description: "Sign in to Console+"
                    consoleChoiceCard: true
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    KeyNavigation.left: desktopChoice
                    KeyNavigation.up: desktopChoice
                    onClicked: root.openSignIn("console")
                }
            }
        }

        RowLayout {
            id: signInScene
            anchors.left: parent.left
            anchors.leftMargin: root.gutter
            anchors.verticalCenter: parent.verticalCenter
            spacing: 56
            width: Math.min(parent.width - 2 * root.gutter, 1080)
            opacity: root.choosing ? 0 : 1
            visible: !root.choosing || opacity > 0.01
            enabled: !root.choosing
            Behavior on opacity { NumberAnimation { duration: 520; easing.type: Easing.InOutCubic } }
            transform: Translate {
                x: root.choosing ? 44 : 0
                Behavior on x { NumberAnimation { duration: 660; easing.type: Easing.OutCubic } }
            }

            ColumnLayout {
                visible: !root.compact
                spacing: 12
                Layout.fillWidth: true
                Layout.minimumWidth: 220
                Text {
                    text: root.consoleMode ? "Console+" : "Desktop"
                    color: root.ink
                    font.pixelSize: 78
                    font.weight: Font.Medium
                    font.letterSpacing: -3.6
                }
                Text {
                    text: root.consoleMode ? "Sign in to your console session" : "Sign in to your Linux desktop"
                    color: root.muted
                    font.pixelSize: 20
                    wrapMode: Text.Wrap
                    Layout.fillWidth: true
                }
            }

            Pane {
                Layout.fillWidth: root.compact
                Layout.preferredWidth: 460
                padding: root.compact ? 24 : 34
                background: Rectangle {
                    radius: root.consoleMode ? 27 : 18
                    border.width: 1
                    border.color: root.consoleMode ? "#668fc6" : "#738393"
                    color: root.consoleMode ? "#de10203c" : "#ec161c28"
                    Behavior on border.color { ColorAnimation { duration: 460 } }
                }

                ColumnLayout {
                    anchors.fill: parent
                    spacing: 16

                    Text {
                        text: root.compact ? (root.consoleMode ? "Sign in to Console+" : "Sign in to Desktop") : "Sign in"
                        color: root.ink
                        font.pixelSize: 27
                        font.weight: Font.DemiBold
                        Layout.bottomMargin: 5
                    }

                    Field {
                        id: account
                        text: root.userSource.lastUser || ""
                        placeholderText: "Username"
                        Accessible.name: "Username"
                        enabled: !root.signingIn
                        Layout.fillWidth: true
                        onAccepted: password.forceActiveFocus(Qt.TabFocusReason)
                    }

                    Field {
                        id: password
                        echoMode: TextInput.Password
                        inputMethodHints: Qt.ImhHiddenText | Qt.ImhSensitiveData | Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase
                        placeholderText: "Linux password"
                        Accessible.name: "Password"
                        enabled: !root.signingIn
                        Layout.fillWidth: true
                        onAccepted: root.signIn()
                    }

                    Text {
                        visible: text.length > 0
                        text: root.message
                        color: root.signingIn ? root.muted : "#ffc2c9"
                        font.pixelSize: 15
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }

                    RowLayout {
                        spacing: 12
                        Layout.topMargin: 6
                        Layout.fillWidth: true

                        Action {
                            text: "Back"
                            enabled: !root.signingIn
                            onClicked: root.goBack()
                        }
                        Action {
                            text: root.signingIn ? "Signing in…" : "Sign in"
                            primary: true
                            Layout.fillWidth: true
                            enabled: !root.signingIn && account.text.trim().length > 0 && password.length > 0
                            onClicked: root.signIn()
                        }
                    }
                }
            }
        }

        Text {
            anchors.left: parent.left
            anchors.bottom: parent.bottom
            anchors.margins: root.gutter
            text: root.choosing ? "←  →   Choose     Enter   Continue" : "Esc   Back"
            color: root.muted
            font.pixelSize: 15
            opacity: root.signingIn ? 0 : 0.83
            Behavior on opacity { NumberAnimation { duration: 240 } }
        }
    }

    component Action: Button {
        id: control
        property bool primary: false
        implicitHeight: 50
        padding: 15
        font.pixelSize: 16
        font.weight: Font.DemiBold
        Keys.onReturnPressed: control.clicked()
        Keys.onEnterPressed: control.clicked()
        contentItem: Text {
            text: control.text
            font: control.font
            color: control.primary && control.enabled ? "#101d35" : root.muted
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
        }
        background: Rectangle {
            radius: root.consoleMode ? 16 : 9
            color: control.primary && control.enabled ? (control.down ? "#80adf7" : root.accent)
                                                      : (control.hovered ? "#283d60" : "#19273d")
            border.width: control.visualFocus ? 2 : 1
            border.color: control.visualFocus ? root.ink : "#687d9c"
            Behavior on color { ColorAnimation { duration: 180 } }
        }
    }

    component Destination: Button {
        id: choice
        property string description: ""
        property bool consoleChoiceCard: false
        readonly property bool emphasized: activeFocus || hovered
        implicitWidth: 380
        implicitHeight: root.compact ? 134 : 203
        padding: root.compact ? 19 : 26
        Accessible.description: description
        Keys.onReturnPressed: choice.clicked()
        Keys.onEnterPressed: choice.clicked()

        transform: Translate {
            y: choice.down ? 2 : choice.emphasized ? -6 : 0
            Behavior on y { NumberAnimation { duration: 280; easing.type: Easing.OutCubic } }
        }

        contentItem: ColumnLayout {
            spacing: 5

            Canvas {
                Layout.preferredWidth: root.compact ? 32 : 45
                Layout.preferredHeight: root.compact ? 27 : 37
                Layout.bottomMargin: root.compact ? 3 : 15
                Accessible.ignored: true
                onPaint: {
                    const ctx = getContext("2d");
                    ctx.reset();
                    ctx.scale(width / 44, height / 36);
                    ctx.strokeStyle = "#b4d5ff";
                    ctx.fillStyle = "#b4d5ff";
                    ctx.lineWidth = 1.8;
                    ctx.lineJoin = "round";
                    ctx.lineCap = "round";
                    ctx.beginPath();
                    if (choice.consoleChoiceCard) {
                        ctx.moveTo(8, 11);
                        ctx.bezierCurveTo(8, 7, 14, 7, 16, 9);
                        ctx.lineTo(28, 9);
                        ctx.bezierCurveTo(32, 6, 36, 8, 37, 12);
                        ctx.lineTo(40, 23);
                        ctx.bezierCurveTo(41, 29, 37, 32, 33, 27);
                        ctx.lineTo(29, 23);
                        ctx.lineTo(15, 23);
                        ctx.lineTo(11, 27);
                        ctx.bezierCurveTo(7, 32, 3, 29, 4, 23);
                        ctx.closePath();
                        ctx.stroke();
                        ctx.beginPath();
                        ctx.moveTo(11, 16); ctx.lineTo(19, 16);
                        ctx.moveTo(15, 12); ctx.lineTo(15, 20);
                        ctx.stroke();
                        ctx.beginPath(); ctx.arc(29, 15, 1.5, 0, Math.PI * 2); ctx.fill();
                        ctx.beginPath(); ctx.arc(33, 18, 1.5, 0, Math.PI * 2); ctx.fill();
                    } else {
                        ctx.roundedRect(4, 5, 36, 23, 3, 3);
                        ctx.moveTo(22, 28); ctx.lineTo(22, 34);
                        ctx.moveTo(15, 34); ctx.lineTo(29, 34);
                        ctx.stroke();
                    }
                }
            }
            Text {
                text: choice.text
                color: root.ink
                font.pixelSize: root.compact ? 23 : 30
                font.weight: Font.DemiBold
            }
            Text {
                text: choice.description
                color: root.muted
                font.pixelSize: 16
                Layout.fillWidth: true
                elide: Text.ElideRight
            }
        }

        background: Rectangle {
            radius: 20
            border.width: choice.emphasized ? 2 : 1
            border.color: choice.emphasized ? "#b1d4ff" : "#617aa7"
            gradient: Gradient {
                GradientStop {
                    position: 0
                    color: choice.emphasized ? "#f0355680" : "#db203454"
                    Behavior on color { ColorAnimation { duration: 280 } }
                }
                GradientStop {
                    position: 1
                    color: choice.emphasized ? "#ee193454" : "#e3132037"
                    Behavior on color { ColorAnimation { duration: 280 } }
                }
            }
        }
    }

    component Field: TextField {
        id: field
        implicitHeight: 55
        padding: 16
        color: root.ink
        placeholderTextColor: root.muted
        selectionColor: root.accent
        selectedTextColor: "#101d35"
        font.pixelSize: 17
        background: Rectangle {
            radius: root.consoleMode ? 15 : 9
            color: "#bd101b2e"
            border.color: field.activeFocus ? root.accent : "#667d9b"
            border.width: field.activeFocus ? 2 : 1
            Behavior on border.color { ColorAnimation { duration: 180 } }
        }
    }

    Shortcut {
        sequence: "Escape"
        enabled: !root.choosing && !root.signingIn
        onActivated: root.goBack()
    }

    Component.onCompleted: {
        revealed = true;
        desktopChoice.forceActiveFocus(Qt.TabFocusReason);
    }
}
