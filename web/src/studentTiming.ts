export const days = ['周日', '周一', '周二', '周三', '周四', '周五', '周六']
export type ClassTime = { weekday: number; start: number; end: number }

// Beijing local minutes since midnight. Block out the round trip and time at the desk.
export function suggest(
  at: number,
  walk: number,
  site: { opens: number; closes: number; waiting: number; minutes: number },
  courses: ClassTime[],
) {
  const start = new Date(at + 28800000)
  const clock = start.getUTCHours() * 60 + start.getUTCMinutes()
  for (let day = 0; day < 7; day++) {
    const lessons = courses
      .filter((c) => c.weekday === (start.getUTCDay() + day) % 7)
      .sort((a, b) => a.start - b.start)
    let departure = Math.max(day === 0 ? clock : 0, site.opens - walk)
    while (departure < site.closes) {
      const arrival = departure + walk
      // Only count people currently in line for a near-term trip.
      const wait = day === 0 && departure - clock < 30 ? site.waiting * site.minutes : 0
      const finish = arrival + wait + site.minutes
      if (finish > site.closes) {
        // A long queue can clear before closing. Defer to the end of the
        // short-term estimate, rather than needlessly skipping the whole day.
        if (wait && clock + 30 + walk + site.minutes <= site.closes) {
          departure = clock + 30
          continue
        }
        break
      }
      const overlap = lessons.find((c) => departure < c.end && finish + walk > c.start)
      if (!overlap)
        return { day, departure, arrival, wait, finish, weekday: days[(start.getUTCDay() + day) % 7] }
      departure = overlap.end
    }
  }
}
