const day = new Intl.DateTimeFormat(undefined, { dateStyle: "medium" })

export function formatDay(time: string): string {
  return day.format(new Date(time))
}
