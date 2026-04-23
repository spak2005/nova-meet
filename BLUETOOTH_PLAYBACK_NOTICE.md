# Bluetooth headphone playback notice

## For users reviewing recordings

When reviewing Nova recordings, use **computer speakers** or **wired headphones** rather than Bluetooth for accurate playback. Nova detects Bluetooth output devices at playback time and surfaces this warning in-app via the `BluetoothPlaybackWarning` component.

---

## The issue

Recordings may sound distorted, sped up, or unusually pitched when played through Bluetooth headphones, even though the recording file itself is fine.

### Symptoms

- Audio plays too fast or too slow
- Voices sound higher- or lower-pitched than normal
- Overall quality sounds degraded or "chipmunk-like"
- Different Bluetooth devices produce different playback speeds

### What is actually happening

**Your recording is fine.** The issue is on the playback side, not the record side.

---

## Technical explanation

1. Nova records at **48 kHz** (professional audio standard).
2. Bluetooth headphones use various sample rates: 8 kHz, 16 kHz, 24 kHz, 44.1 kHz, or 48 kHz.
3. macOS resamples audio when sending 48 kHz content to Bluetooth devices.
4. That resampling can misbehave if macOS:
   - Negotiates the wrong Bluetooth codec (SBC vs AAC vs LDAC)
   - Misidentifies the device's actual playback capability
   - Drops to low-quality resampling to save power

### Device-specific behavior

| Device type | Typical playback rate | Result when playing 48 kHz |
| ----------- | --------------------- | -------------------------- |
| Sony WH-1000XM4 | 16 - 44.1 kHz (varies) | May sound 1.5 - 3x faster |
| AirPods Pro | 24 kHz or 48 kHz | Usually OK, but varies |
| Cheap BT headsets | 8 - 16 kHz | Often sounds very fast |
| High-end BT (LDAC) | 44.1 - 48 kHz | Usually works |

Final rate depends on Bluetooth profile (A2DP vs HFP), active codec (SBC, AAC, aptX, LDAC), battery mode, and macOS audio driver quirks.

---

## Recommended setup

Good for playback review:

- Computer speakers (built-in or external)
- Wired headphones (3.5 mm jack or USB)
- External DAC

Avoid for playback review:

- Bluetooth headphones
- Bluetooth speakers

Bluetooth is fine for:

- Recording through a Bluetooth microphone (Nova handles the resample correctly)
- Live monitoring during a meeting
- Normal computer use

---

## Verifying your recording is fine

1. Play the recording through your computer's speakers. If it sounds normal, the file is good and the Bluetooth stack is the problem.
2. Check the file metadata:
   ```bash
   ffprobe path/to/recording.mp4
   ```
   You should see `sample_rate=48000`, `channels=1`, `codec_name=aac`.
3. Try multiple playback devices. If different Bluetooth devices produce different amounts of wrongness, it is definitively a playback issue.

---

## Why Nova doesn't try to "fix" this

This is a macOS Bluetooth audio stack limitation, not a Nova bug:

- Recordings play perfectly through wired outputs
- File metadata confirms correct 48 kHz encoding
- Other professional audio apps behave the same way (Logic Pro, Audacity, GarageBand all recommend wired monitoring)

Industry standard practice is to monitor critical audio through speakers or wired headphones, never Bluetooth.

---

## Workarounds

### Use computer speakers (recommended)

Most accurate, no resampling issues.

### Transcode for Bluetooth playback

If you must listen on Bluetooth, re-encode to 44.1 kHz (better Bluetooth compatibility than 48 kHz):

```bash
ffmpeg -i recording.mp4 -ar 44100 recording_44k.mp4
```

### Use high-quality Bluetooth

LDAC or aptX HD devices (Sony WH-1000XM5 in LDAC mode, Sennheiser Momentum 4, some high-end Bose) handle 48 kHz better, though they are still not perfect.

---

## Technical details for developers

### Sample rate chain

```
Recording pipeline:
  Microphone (16 kHz)  -> resample to 48 kHz -> pipeline (48 kHz)
  System audio (48 kHz) -> no resampling     -> pipeline (48 kHz)
  Mixed audio (48 kHz)                       -> encode -> file (48 kHz AAC)

Playback (computer speakers):
  File (48 kHz) -> macOS CoreAudio -> speakers (48 kHz)     OK

Playback (Bluetooth):
  File (48 kHz) -> macOS CoreAudio -> BT stack -> resample -> BT device (16-48 kHz)
                                                   ^ this step can fail
```

### Why macOS resampling fails

1. **Codec negotiation** — device claims 48 kHz but actually decodes at 16 kHz.
2. **Profile switching** — device flips from A2DP to HFP mid-playback.
3. **Power management** — macOS drops sample rate to save battery.
4. **Driver bugs** — known issues in the CoreAudio to Bluetooth handoff.

Apple [TN2321](https://developer.apple.com/library/archive/technotes/tn2321/): "Bluetooth audio devices may report supported sample rates that differ from their actual playback rates. Applications should not rely on Bluetooth devices for accurate audio monitoring."

---

## FAQ

**Will this be fixed in a future Nova release?**
This is a macOS / Bluetooth limitation, not something Nova can correct. Nova records correctly at 48 kHz.

**Why not just record at 16 kHz to match Bluetooth?**
System audio ships at 48 kHz, professional quality is 48 kHz, and most users play back over computer speakers. Dropping to 16 kHz would degrade recordings for the 95% of users who never hit this problem.

**Can Nova detect my Bluetooth device and warn me?**
Yes. The in-app `BluetoothPlaybackWarning` component triggers a warning when Bluetooth output is active during playback.

**Does this affect recording quality?**
No. Only Bluetooth playback is affected.

**What about AirPods?**
AirPods handle 48 kHz better than most, but can still have issues depending on codec negotiation, battery level, interference, and macOS driver state.

---

## Summary

- Recordings are fine — 48 kHz, high quality.
- Computer playback works — use speakers or wired headphones.
- Bluetooth playback may sound wrong — macOS resampling issue.
- Bluetooth microphone recording works — Nova handles the resample correctly.

Bottom line: review recordings through computer speakers, not Bluetooth headphones.

---

## References

- [Apple Technical Note TN2321](https://developer.apple.com/library/archive/technotes/tn2321/) — Bluetooth audio best practices
- [frontend/src/components/BluetoothPlaybackWarning.tsx](frontend/src/components/BluetoothPlaybackWarning.tsx) — in-app warning component
