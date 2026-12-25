/* SPDX-FileCopyrightText: Copyright the OST contributors
 * SPDX-License-Identifier: MIT
 *
 * The AppImage's OpenSSL 3 probe (desktop/packaging/appimage-openssl3.sh):
 * linked with libssl.so.3 and libcrypto.so.3 and nothing else but the C
 * library, so `ld-linux --list` on it says whether the system's own loader
 * finds those two, and only those two. AppRun lists it, never runs it.
 */
int main(void) { return 0; }
