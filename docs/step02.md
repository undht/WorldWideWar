# Kestrel Crossing desktop playtest

## Linux

The original release build at 68bba27 ran under Debian 13 on an isolated Xvfb display at 1280 × 720, with a 960 × 600 client area and a separate save directory. X11 clicks exercised the actual release binary. The window, route previews, score, status, controls and notifications fit without clipping at this size.

1. Play advanced to H1. Pause held the clock while saving. Fast advanced the clock to H8, where the save showed zero power before H6 and four points of power from H6 onward.
2. Switching from rail to the valley at H8 predicted H12. The log showed no brigade power at H8–11 and five at H12. A save at H25 recorded score 8–0 and zero available rail capacity in the UI.
3. Restart returned to H0. Load restored H25 paused. Saving again after waiting produced identical JSON bytes.

The initial display moved an arrived formation's arrival label forward with the clock. At H8 it said H8 instead of H6. At H25 it said H25 instead of H12. The fixed client uses the committed arrival time and distinguishes arrival from an alternative route preview. A desktop unit test covers both routes. The rail status text now distinguishes the warning, closure and reopening.

The corrected release loaded the old H25 save, showed “Arrived H12” and zero rail capacity, and wrote back identical save bytes. It showed capacity four and the reopened message at H35, ended automatically at H72 with an 8–0 victory, then restarted paused with 500 stock per side, empty orders and an empty log.

## Windows

The [Windows playtest](https://github.com/undht/WorldWideWar/actions/runs/53155330049) ran the native release binary at e152e02 on a hosted Windows runner (build 26100, display 1024 × 768, client 960 × 600). Mesa llvmpipe provided software OpenGL for this VM only. The Windows taskbar covered about 40 pixels of unused bottom margin. All labels, buttons and notifications were visible. Review placement again when adding the resizable map.

Play advanced to H1, pause held across saves, and Fast advanced to H9. Rail power started at the predicted H6. Switching to valley at H9 correctly forecast H13. Power was zero at H12 and five at H13. The H24 save had 12–5 points. Restart cleared the clock to H0. Load restored H24 paused with “Arrived H13” and the closed rail warning visible. Saving again produced identical bytes.

To repeat, dispatch [Windows desktop playtest](../.github/workflows/playtest.yml) in GitHub Actions. Its [script](../tools/playtest.ps1) drives the native window through mouse events, checks actual saves and captures the client area for inspection. Download the Kestrel-Windows-playtest artifact to inspect the images. Hours can vary with frame scheduling. The test checks the arrival relative to the actual switch.

## Scope

These checks cover the fixed-size scenario client. Physical GPU performance, high-DPI scaling, alternative resolutions and first-time player comprehension are separate tests. Use an isolated profile for manual testing. Save overwrites the single file in the user's home directory.
