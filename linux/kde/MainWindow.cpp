#include "MainWindow.h"
#include <QCoreApplication>

namespace kde {
MainWindow::MainWindow() {
    setWindowTitle(QCoreApplication::applicationName());
    resize(360, 180);
    auto font = label.font();
    font.setPointSizeF(font.pointSizeF() * 1.8);
    label.setFont(font);
    rows.addStretch();
    rows.addWidget(&label, 0, Qt::AlignHCenter);
    rows.addWidget(&button, 0, Qt::AlignHCenter);
    rows.addStretch();
    connect(&button, &QPushButton::clicked, this, &MainWindow::toggled);
}

void MainWindow::setText(const QString &status, const QString &action) {
    label.setText(status);
    button.setText(action);
}

void MainWindow::open() {
    show();
    raise();
    activateWindow();
}
} // namespace kde
