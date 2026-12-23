const day = new Intl.DateTimeFormat(undefined, { dateStyle: "medium" })
const dayAndTime = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" })

export function formatDay(time: string): string {
  return day.format(new Date(time))
}

export function formatDayAndTime(time: string): string {
  return dayAndTime.format(new Date(time))
}
