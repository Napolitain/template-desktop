#include "Instance.h"
#include <QCoreApplication>
#include <QDBusConnectionInterface>
#include <QDBusMessage>
#include <QDBusReply>
#include <QLockFile>
#include <QStandardPaths>
#include <QTimer>

namespace kde {
namespace {
constexpr auto devRole = "io.github.napolitain.template.Development";
constexpr auto releaseRole = "io.github.napolitain.template.Release";
constexpr auto objectPath = "/Instance";
constexpr auto interface = "io.github.napolitain.template.Instance";

QString lockPath() {
    return QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation) +
           "/io.github.napolitain.template.start.lock";
}

QString owner(const QDBusConnection &bus, const QString &name) {
    return bus.interface()->serviceOwner(name).value();
}

void request(const QDBusConnection &bus, const QString &peer,
             const QString &method) {
    bus.call(
        QDBusMessage::createMethodCall(peer, objectPath, interface, method),
        QDBus::Block, 8000);
}

bool quitDevelopment(const QDBusConnection &bus) {
    const auto peer = owner(bus, devRole);
    if (peer.isEmpty()) {
        return true;
    }
    request(bus, peer, "quit");
    if (owner(bus, devRole) != peer) {
        return true;
    }
    qCritical("Template Dev did not release the desktop session.");
    return false;
}
} // namespace

Instance::Instance(bool development)
    : dev(development), bus(QDBusConnection::sessionBus()),
      watch(devRole, bus, QDBusServiceWatcher::WatchForUnregistration, this) {
    connect(&watch, &QDBusServiceWatcher::serviceUnregistered, this,
            &Instance::resume);
}

Instance::~Instance() {
    releaseDesktop();
    if (ownsRole) {
        bus.unregisterService(dev ? devRole : releaseRole);
    }
}

Instance::Start Instance::start() {
    if (!bus.isConnected() ||
        !bus.registerObject(objectPath, this,
                            QDBusConnection::ExportScriptableSlots)) {
        qCritical("Template needs a working session bus for desktop handoff.");
        return Start::Failed;
    }
    // Serialize competing launches, including two flavors starting together.
    // A running app always services park/quit without acquiring this lock.
    QLockFile lock(lockPath());
    if (!lock.tryLock(8000)) {
        qCritical("Timed out waiting for a Template launch to finish.");
        return Start::Failed;
    }
    return startLocked();
}

Instance::Start Instance::startLocked() {
    const auto *const role = dev ? devRole : releaseRole;
    ownsRole = bus.registerService(role);
    // Opening any release ends Dev. A parked release then resumes itself.
    if (!dev && !quitDevelopment(bus)) {
        return Start::Failed;
    }
    if (!ownsRole) {
        const auto peer = owner(bus, role);
        if (peer.isEmpty()) {
            return Start::Failed;
        }
        request(bus, peer, "show");
        return Start::Duplicate;
    }

    const auto previous = owner(bus, busName);
    if (!previous.isEmpty()) {
        if (!dev || previous != owner(bus, releaseRole)) {
            qCritical("Another program owns this app's name on the bus.");
            return Start::Failed;
        }
        request(bus, previous, "park");
        if (owner(bus, busName) == previous) {
            qCritical("The running Template could not yield to Template Dev.");
            return Start::Failed;
        }
    }
    if (!claimDesktop()) {
        return Start::Failed;
    }
    show();
    return Start::Active;
}

bool Instance::claimDesktop() {
    if (!bus.registerService(busName)) {
        return false;
    }
    active = true;
    parked = false;
    emit activate();
    if (showOnResume) {
        showOnResume = false;
        show();
    }
    return true;
}

void Instance::releaseDesktop() {
    if (active) {
        active = false;
        emit deactivate(); // Destroy the tray and window first.
        bus.unregisterService(busName);
    }
}

bool Instance::park() {
    if (dev || !calledFromDBus() ||
        message().service() != owner(bus, devRole)) {
        return false;
    }
    parked = true;
    releaseDesktop();
    return true;
}

void Instance::quit() {
    parked = false;
    releaseDesktop();
    if (ownsRole) {
        bus.unregisterService(dev ? devRole : releaseRole);
        ownsRole = false;
    }
    QCoreApplication::quit();
}

void Instance::show() {
    if (active) {
        emit showRequested();
    } else {
        showOnResume = parked;
    }
}

void Instance::resume() {
    if (!parked || !ownsRole) {
        return;
    }
    QLockFile lock(lockPath());
    if (!lock.tryLock()) {
        QTimer::singleShot(100, this, &Instance::resume);
        return;
    }
    if (!owner(bus, devRole).isEmpty()) {
        return;
    }
    if (!claimDesktop()) {
        qWarning("Could not restore Template after the development session.");
        QCoreApplication::quit();
    }
}
} // namespace kde
