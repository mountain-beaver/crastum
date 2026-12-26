# Atlas · interface contract

Use Atlas-Next.html as the primary interactive reference. Its visual language, English strings and testable interactions supersede earlier drafts. The learning workspace opens on the unit circle. Keep the experiment in the conversation. A secondary panel appears only on demand. No permanent third column and no introductory marketing page.

## Shell and interaction

| Area | Initial presentation | Behavior |
|---|---|---|
| Sidebar | 243–312 px, grouped subjects and recent threads | Collapse, new session, local search and pinned settings. Preserve scroll and active child. |
| Header | 48 px, subject and lesson | Long names truncate visually with full accessible label. Notes, attempts and actions on the right. |
| Conversation | Centered width up to 820 px | Learner on right, tutor on left, one inline activity, prediction, feedback and next action. Preserve reading position. |
| Composer | Bottom of the content column | Add snapshot or notes, mode and provider controls, draft, Send or Cancel. Never cover the last answer. |
| Tools | On-demand notes and attempts | Restore focus to the trigger. Keep thread identity visible. |
| Secondary routes | Width up to 910 px | Same shell with return to active lesson. Preserve each selected tab. |

Prefer Inter with system fallback. Use the licensed glyphs in the prototype. Sidebar #0E0F10, background #121314, surfaces #1B1C1F, separators #27282B, main text #E5E6EA, plot #A3B6FF and projection #7CD9C4. Use 13 px navigation, 15 px body, 12 px metadata, 29 px page headings. Keep motion short and respect reduced motion. Show state using words or symbols as well as color.

## Screen map

- **My plan.** Today, Curriculum, Progress. Edit goal, days and duration. Preview the full path with reserve, apply or cancel, and undo the latest change. Show placement recommendations separately before changing order.
- **Practice.** Quick check, exam, due reviews, delayed transfer and history. On exit offer resume or explicit discard. During an exam isolate the workspace from all help. The result view pairs the learner’s answer with a worked explanation.
- **Lab.** Switch between solids and linked lesson graphs. Keep radius, height, slice and result together. In portrait put controls below the model. The data table must follow the same state and units.
- **Library.** Separate built-in lessons, imported materials and private notes. Preview TXT or MD before attaching it. Include empty, oversized, unreadable and duplicate states. Backup restoration belongs to Settings.
- **Skills.** Five groups with trigger, inputs, instruction, concrete example, sample output and check. Distinguish preference, active integration and required audit.
- **Settings.** Interface, Models, Data. Show exact destination, consent, cancellation, timeout, failure, storage status, backup preview and conflict options. No working credentials field in the offline reference.

## Scene invariants

| Scene | Controls and required checks |
|---|---|
| Sine and oscillation | 0–360 degrees, initial sine angle 55°. Keep the same vertical scale for both panels. Compute angle in radians. At 0°, 90°, 180°, 270°, 360° the heights are 0, 1, 0, −1, 0. A full turn takes nine seconds. |
| Vertex form | The pack vector [a2,h,k] means y=(a2/2)(x−h)²+k. Integers a2 from −6 to 6, h and k from −3 to 3. Zero a2 yields a constant with no unique vertex. Never set it as a vertex goal. |
| Slope | y=mx in the prototype. For a translated line use [m2,b] with half-integer slope and integer intercept. Zero slope is valid. |
| Current | I=U/4 for an ideal fixed 4 Ω resistor. Display volts and amperes. |
| Binary examples | Integer step or bit count from 0 to 6. Use 64/2ⁿ and 2ⁿ. Give exact table rows for discrete inputs. |
| Solids | Radius 1–5 cm, height 2–9 cm, slice fraction q from 0 to 1 above base. Cylinder radius r and cone radius r(1−q). Cross-sectional area πρ². Volume πr²h or πr²h/3. Camera rotation never changes measurements. |

For a solid ring use coordinates (ρ cos θ, qh, ρ sin θ). Rotate around the vertical axis, project with elevation and sort translucent faces by depth. Support touch, arrows, reset and the current slice in a table. No continuous frames at rest. In a future GPU renderer preserve the analytical model as the source of truth.

## Keyboard and phones

Ctrl/Cmd K searches, Ctrl/Cmd B toggles the sidebar and Ctrl/Cmd N requests a new lesson where the host permits. Enter sends, Shift Enter adds a line, Escape closes the top layer. Arrow keys move sliders and rotate solids. Preserve labeled controls for every shortcut. Prevent tab focus from escaping overlays. Restore focus, selection and scroll on return. Announce committed changes and errors without reading every animation frame.

Below 1040 px use a drawer. At 800 px stack lab controls. At 650 px reduce horizontal margins. On short phones compact the idle composer, keep its controls reachable on focus and allow scrolling. Aim for 44 px hit areas. Confirm real software-keyboard behavior separately. Use the seven viewports listed in VERIFICATION.md and compare visual states after wrong answers, failed saves, cancelled requests and resume.
