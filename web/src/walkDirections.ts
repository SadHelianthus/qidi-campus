// Campus coordinates run east along x, south along z. These are route previews, not GPS positions.
import type { WalkingLeg } from './pickupRoute'
import type { Point } from './deliveryRoute'

export type Maneuver = 'straight' | 'left' | 'right' | 'back' | 'arrive'
export interface Cue {
  leg: number
  action: Maneuver
  heading: number
  points: Point[]
  meters: number
  before: number
}
const bearing = (a: Point, b: Point) => (Math.atan2(b[0] - a[0], a[1] - b[1]) * 180) / Math.PI
export const cardinal = (angle: number) =>
  ['北', '东北', '东', '东南', '南', '西南', '西', '西北'][(Math.round(angle / 45) + 8) % 8]
const diff = (a: number, b: number) => ((b - a + 540) % 360) - 180

// Group successive road edges while their direction is similar. Always break at a station,
// including two stops sharing a road vertex, so the preview never skips a destination.
export function directions(legs: WalkingLeg[]): Cue[] {
  const cues: Cue[] = []
  let covered = 0
  legs.forEach(({ points }, leg) => {
    let cue: Cue | undefined
    let previous = 0
    for (let i = 1; i < points.length; i++) {
      const a = points[i - 1],
        b = points[i]
      const distance = Math.hypot(b[0] - a[0], b[1] - a[1])
      if (!distance) continue
      const angle = bearing(a, b)
      const bend = diff(previous, angle)
      if (!cue || Math.abs(bend) >= 37 || Math.abs(diff(cue.heading, angle)) >= 55) {
        const change = cue && Math.abs(bend) < 37 ? diff(cue.heading, angle) : bend
        const action: Maneuver = !cue
          ? 'straight'
          : Math.abs(change) >= 156
            ? 'back'
            : change > 0
              ? 'right'
              : 'left'
        cue = { leg, action, heading: angle, points: [a], meters: 0, before: covered }
        cues.push(cue)
      }
      cue.points.push(b)
      cue.meters += distance
      covered += distance
      previous = angle
    }
    if (points.length)
      cues.push({
        leg,
        action: 'arrive',
        heading: previous,
        points: [points[points.length - 1]],
        meters: 0,
        before: covered,
      })
  })
  return cues
}
