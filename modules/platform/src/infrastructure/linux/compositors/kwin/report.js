// Runs inside KWin and tells silmaril where the windows are, each time that changes. It changes nothing.
// `silmaril` holds the address to report to, and `keepsGoing` whether to report more than once.

const describe = (window) => {
    const place = ({ x, y, width, height }) => ({ x, y, width, height });
    const desktop = workspace.currentDesktopForScreen && window.output
        ? workspace.currentDesktopForScreen(window.output)
        : workspace.currentDesktop;
    const isHere = window.desktops.length === 0 || window.desktops.includes(desktop);
    const isInActivity = window.activities.length === 0 || window.activities.includes(workspace.currentActivity);

    return {
        id: window.internalId.toString(),
        parent: window.transientFor ? window.transientFor.internalId.toString() : null,
        app: window.desktopFileName,
        title: window.caption,
        pid: window.pid,
        frame: place(window.frameGeometry),
        content: place(window.clientGeometry),
        screen: window.output ? window.output.name : null,
        is_shown: isHere && isInActivity && !window.minimized && !window.hidden && !window.deleted,
        is_active: window.active,
        is_popup: window.popupWindow,
        is_normal: window.normalWindow || window.dialog,
        // KWin draws the tooltips of the title bars itself: they have no process.
        is_negligible: window.desktopWindow || window.tooltip || window.onScreenDisplay || window.pid <= 0,
    };
};

let last = "";
const report = () => {
    const screens = workspace.screens.map((screen) => ({
        name: screen.name,
        x: screen.geometry.x,
        y: screen.geometry.y,
        scale: screen.devicePixelRatio,
    }));
    const desk = JSON.stringify({ windows: workspace.stackingOrder.map(describe), screens });
    if (desk === last) return;

    last = desk;
    callDBus(silmaril, "/silmaril/kwin", "dev.silmaril.KWin", "Report", desk);
};

const follow = (window) => {
    const changes = [
        "frameGeometryChanged",
        "clientGeometryChanged",
        "stackingOrderChanged",
        "minimizedChanged",
        "hiddenChanged",
        "desktopsChanged",
        "activitiesChanged",
        "outputChanged",
    ];
    for (const change of changes) window[change]?.connect(report);
};

if (keepsGoing) {
    workspace.stackingOrder.forEach(follow);
    workspace.windowAdded.connect((window) => {
        follow(window);
        report();
    });
    for (const change of ["windowRemoved", "windowActivated", "currentDesktopChanged", "currentActivityChanged", "screensChanged"])
        workspace[change].connect(report);
}
report();
