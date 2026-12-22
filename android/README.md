# Teamy Git on Android

A dependency-free Android client for one explicitly shared, pinned desktop folder
comparison. It lists changed files and pages through their unified diffs.
Java rows have syntax colors. Pinch on a diff (or use A−/A+) to resize
the code while retaining your reading position. Use Wrap to toggle line wrapping
independently of zoom; the default is on in portrait and off in landscape.
When wrap is off, swipe sideways to reach the end of a long line.

Open the diff actions menu (⋮) and choose **Copy file path** for the
exact review-relative path. Choose **Select lines**, or long-press the line
number gutter. Tap the first and last rows on this page (scroll between taps
if needed), then **Copy reference** for paste-ready Markdown with the review,
path, line ranges, and selected diff rows. Use Cancel or Android Back to
exit without copying. The normal single-line text selector still works.
**Try a sample review offline** opens a small built-in demo with no connection.

## Try a desktop review

1. On Teamy Desktop, create a folder comparison with `teamy-git review folders` or
   choose the ID of an existing folder comparison from `teamy-git session list`.
2. Provision a new random 64-hex-character review token. Keep the token in a
   user-private local file outside the repo, and share it only with the
   intended reader. Start the read-only loopback service:

   ```powershell
   teamy-git serve --session <session-id> --token-file <private-token-file> --port 18764
   ```

3. In a second terminal, make only that service reachable with Tailscale
   **Serve**. Check existing Serve configuration before choosing the port, and
   restrict access to the intended clients in your tailnet policy. Do not use
   public **Funnel**.

   ```powershell
   tailscale serve status
   tailscale serve --bg --https=8443 http://127.0.0.1:18764
   ```

4. On Android, connect Tailscale, install the APK, enter the HTTPS `.ts.net`
   origin printed by Serve (include `:8443`, no path), and paste the token. The
   desktop can remain locked, but it must stay awake with the service running.
   The app remembers the server address. Enable **Remember token on this phone**
   to save the token encrypted with a key in Android Keystore, bound to that
   HTTPS origin. Use **Forget saved connection** to remove both. Diff source
   is never saved to disk.

When finished, turn off the Serve port you used and stop `teamy-git serve`
with Ctrl+C in its terminal. Do not reset unrelated Serve routes.

```powershell
tailscale serve --https=8443 off
```

## Build the test APK

Open this directory in Android Studio with SDK 35, or use PowerShell with a
local JDK and Android SDK platform/build-tools 35.0.0:

```powershell
./build-debug.ps1 -SdkRoot $env:ANDROID_HOME
```

The script generates a unique test signing key unless a dedicated debug
keystore is passed with `-DebugKeystore`. Keep that key private and out of the
repo. The same signing identity is needed to update an already installed copy.
This is a sideloadable test app, not a Play Store release.

### One-paste setup

Copy the entire one-line connection string and tap **Paste connection string**.
Verify the autofilled Tailscale address before tapping **Connect**. The app
never reads the clipboard automatically or connects on paste alone.

    teamy-git:v1 https://<desktop>.<tailnet>.ts.net:8443 <64-hex-token>

Treat the string like a password: anyone with it and access to the tailnet
listener can read the shared review.
### Distraction-free diff

Swipe up over the diff to hide the app toolbar and Android status icons. Swipe
down over the code to restore them, or swipe from the system's top edge to
temporarily see the status bar. Android navigation stays available. Swiping
sideways to pan or using two fingers to resize text does not hide the toolbar.
While reading on Android 11 or later, the diff also takes back the portrait
camera-cutout strip. The toolbar and its normal safe area return when you
swipe down; side cutouts and the bottom navigation area remain protected.