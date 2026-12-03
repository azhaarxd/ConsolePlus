import QtQuick

Item {
    id: scene

    required property string mode
    property real clock: 0
    readonly property real consoleMix: mode === "console" ? 1 : 0
    readonly property real desktopMix: mode === "desktop" ? 1 : 0

    // The base gradient remains visible with a software Qt renderer.
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0; color: scene.mode === "desktop" ? "#151d26" : "#233d7a" }
            GradientStop { position: 1; color: "#070a17" }
        }
    }

    ShaderEffect {
        anchors.fill: parent
        readonly property real aspect: width / Math.max(1, height)
        property real clock: scene.clock
        property real consoleMix: scene.consoleMix
        property real desktopMix: scene.desktopMix
        fragmentShader: "atmosphere.frag.qsb"

        Behavior on consoleMix { NumberAnimation { duration: 900; easing.type: Easing.InOutCubic } }
        Behavior on desktopMix { NumberAnimation { duration: 850; easing.type: Easing.InOutCubic } }
    }

    FrameAnimation {
        running: scene.visible
        onTriggered: scene.clock = elapsedTime
    }
}
