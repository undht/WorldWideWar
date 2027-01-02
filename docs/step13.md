# Step 13 · Supply drill and campaign review

Open **Tutorial** or press **F1** on the map. The campaign pauses. The drill runs in a separate scenario, with the opponent stationary. It never writes to the campaign save. Use **Exit tutorial** or **Esc** to return paused. **Retry** resets the drill clock.

The timer starts when the drill opens. A player must identify the constraint, select an upstream destination, issue a legal order and advance two hours. The drill checks the actual deliveries to both brigades before reporting success. Five minutes is a target. Slower players can finish without a timeout.

At H72, control of Kestrel Crossing decides the result. The summary compares both armies and links to the latest battle at the crossing. An undersupplied brigade-hour means one brigade received fewer than five units in one simulation hour. Return to the map and use **View summary** to reopen the report.

## First-time player test

Recruit a player who has never used the map or seen the solution. Keep the notes below out of view. Ask them to open Tutorial and restore full supply to both brigades, then explain what changed. Offer no outside hints. Observe from the first tutorial screen through the confirmation. Record the first attempt even if they retry.

| Observation | Result |
|---|---|
| First-time participant | Pending |
| Elapsed time, initial diagnosis and retries | Pending |
| Both brigades supplied within 300 seconds without coaching | Pending |
| Explanation of why moving one brigade helped | Pending |

## Developer checks

At `ccc5675` the Linux release ran on an isolated X11 display. At 1280 × 720, a scripted operator tried the wrong answer, then the correct answer, moved A1 from Fern Hollow to Willow Ford and advanced H7 to H9. Both deliveries rose from 3/5 to 5/5. The main campaign encoded identically before and after the drill. This run measures functionality only.

After resuming at 6×, the H72 summary correctly recorded a defeat for Alder despite holding nine provinces. Veyra held the objective. The report matched the H3 combat record with power 23–37 and losses 25–12. The map also rendered upright at 1920 × 1080. The earlier upside-down screenshot was caused by applying a second Y inversion in the window camera.
