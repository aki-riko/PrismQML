// coding: utf-8
// Copyright 2026 aki-riko
// SPDX-License-Identifier: MIT
// This file is part of PrismQML, licensed under MIT.
// PrismQML C++ 宿主 - Windows 弹层 owner 修复
#include "prism/WindowHelper.h"

#include <QWindow>

#ifdef Q_OS_WIN
#  include <windows.h>
#endif

namespace prism {

bool WindowHelper::ensurePopupWindowOwner(
    const QVariant &popupWindow, const QVariant &ownerWindow) {
#ifdef Q_OS_WIN
    QObject *popupObject = qvariant_cast<QObject *>(popupWindow);
    QObject *ownerObject = qvariant_cast<QObject *>(ownerWindow);
    auto *nativePopupWindow = qobject_cast<QWindow *>(popupObject);
    auto *nativeOwnerWindow = qobject_cast<QWindow *>(ownerObject);
    if (!nativePopupWindow || !nativeOwnerWindow
        || (nativePopupWindow->flags() & Qt::WindowType_Mask) != Qt::Popup) {
        return false;
    }

    const qulonglong popupId = static_cast<qulonglong>(nativePopupWindow->winId());
    const qulonglong ownerId = static_cast<qulonglong>(nativeOwnerWindow->winId());
    if (!popupId || !ownerId || popupId == ownerId)
        return false;

    const HWND popupHwnd = reinterpret_cast<HWND>(popupId);
    const HWND ownerHwnd = reinterpret_cast<HWND>(ownerId);
    DWORD popupProcessId = 0;
    DWORD ownerProcessId = 0;
    if (!GetWindowThreadProcessId(popupHwnd, &popupProcessId)
        || !GetWindowThreadProcessId(ownerHwnd, &ownerProcessId)
        || popupProcessId != GetCurrentProcessId()
        || ownerProcessId != popupProcessId) {
        return false;
    }

    if (GetWindow(popupHwnd, GW_OWNER) != ownerHwnd) {
        SetLastError(ERROR_SUCCESS);
        const LONG_PTR previousOwner = SetWindowLongPtrW(
            popupHwnd,
            GWLP_HWNDPARENT,
            reinterpret_cast<LONG_PTR>(ownerHwnd));
        if (!previousOwner && GetLastError() != ERROR_SUCCESS)
            return false;
        if (GetWindow(popupHwnd, GW_OWNER) != ownerHwnd)
            return false;
    }

    return SetWindowPos(
        popupHwnd,
        HWND_TOP,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
#else
    Q_UNUSED(popupWindow);
    Q_UNUSED(ownerWindow);
    return false;
#endif
}

bool WindowHelper::clearPopupWindowOwner(
    const QVariant &popupWindow, const QVariant &ownerWindow) {
#ifdef Q_OS_WIN
    // Mirror Python _clear_popup_owner_with_api: only a same-process Popup
    // window owned by the given owner may be detached. Detaching lets Qt
    // destroy the popup itself during teardown instead of Windows cascading
    // the destroy from the owner HWND, which produced External WM_DESTROY.
    // 对齐 Python _clear_popup_owner_with_api: 只允许解除同进程、由指定宿主
    // 拥有的 Popup 窗口。解除后由 Qt 在拆解期自行销毁弹层, 避免 Windows 从宿主
    // HWND 级联销毁而报 External WM_DESTROY。
    QObject *popupObject = qvariant_cast<QObject *>(popupWindow);
    QObject *ownerObject = qvariant_cast<QObject *>(ownerWindow);
    auto *nativePopupWindow = qobject_cast<QWindow *>(popupObject);
    auto *nativeOwnerWindow = qobject_cast<QWindow *>(ownerObject);
    if (!nativePopupWindow || !nativeOwnerWindow
        || (nativePopupWindow->flags() & Qt::WindowType_Mask) != Qt::Popup) {
        return false;
    }

    const HWND popupHwnd = reinterpret_cast<HWND>(nativePopupWindow->winId());
    const HWND ownerHwnd = reinterpret_cast<HWND>(nativeOwnerWindow->winId());
    if (!popupHwnd || !ownerHwnd || popupHwnd == ownerHwnd)
        return false;

    DWORD popupProcessId = 0;
    DWORD ownerProcessId = 0;
    if (!GetWindowThreadProcessId(popupHwnd, &popupProcessId)
        || !GetWindowThreadProcessId(ownerHwnd, &ownerProcessId)
        || popupProcessId != GetCurrentProcessId()
        || ownerProcessId != popupProcessId) {
        return false;
    }

    const HWND currentOwner = GetWindow(popupHwnd, GW_OWNER);
    if (!currentOwner)
        return true;
    if (currentOwner != ownerHwnd)
        return false;

    SetLastError(ERROR_SUCCESS);
    const LONG_PTR previousOwner =
        SetWindowLongPtrW(popupHwnd, GWLP_HWNDPARENT, 0);
    if (!previousOwner && GetLastError() != ERROR_SUCCESS)
        return false;
    return GetWindow(popupHwnd, GW_OWNER) == nullptr;
#else
    Q_UNUSED(popupWindow);
    Q_UNUSED(ownerWindow);
    return false;
#endif
}

bool WindowHelper::releasePopupWindowCapture(
    const QVariant &popupWindow, const QVariant &ownerWindow) {
#ifdef Q_OS_WIN
    QObject *popupObject = qvariant_cast<QObject *>(popupWindow);
    QObject *ownerObject = qvariant_cast<QObject *>(ownerWindow);
    auto *nativePopupWindow = qobject_cast<QWindow *>(popupObject);
    auto *nativeOwnerWindow = qobject_cast<QWindow *>(ownerObject);
    if (!nativePopupWindow || !nativeOwnerWindow
        || (nativePopupWindow->flags() & Qt::WindowType_Mask) != Qt::Popup) {
        return false;
    }

    const HWND popupHwnd = reinterpret_cast<HWND>(nativePopupWindow->winId());
    const HWND ownerHwnd = reinterpret_cast<HWND>(nativeOwnerWindow->winId());
    if (!popupHwnd || !ownerHwnd || popupHwnd == ownerHwnd)
        return false;

    DWORD popupProcessId = 0;
    DWORD ownerProcessId = 0;
    if (!GetWindowThreadProcessId(popupHwnd, &popupProcessId)
        || !GetWindowThreadProcessId(ownerHwnd, &ownerProcessId)
        || popupProcessId != GetCurrentProcessId()
        || ownerProcessId != popupProcessId
        || GetWindow(popupHwnd, GW_OWNER) != ownerHwnd
        || GetCapture() != ownerHwnd) {
        return false;
    }

    const bool mouseButtonDown =
        (GetAsyncKeyState(VK_LBUTTON) & 0x8000) != 0
        || (GetAsyncKeyState(VK_RBUTTON) & 0x8000) != 0
        || (GetAsyncKeyState(VK_MBUTTON) & 0x8000) != 0
        || (GetAsyncKeyState(VK_XBUTTON1) & 0x8000) != 0
        || (GetAsyncKeyState(VK_XBUTTON2) & 0x8000) != 0;
    if (mouseButtonDown || !ReleaseCapture())
        return false;
    return GetCapture() == nullptr;
#else
    Q_UNUSED(popupWindow);
    Q_UNUSED(ownerWindow);
    return false;
#endif
}

}  // namespace prism
