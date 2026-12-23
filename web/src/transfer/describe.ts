const UNITS = ["byte", "kilobyte", "megabyte", "gigabyte"]

/** Such as "1.2 GB". */
export function formatSize(bytes: number): string {
  const power = Math.min(Math.floor(Math.log10(Math.max(bytes, 1)) / 3), UNITS.length - 1)
  const format = new Intl.NumberFormat(undefined, {
    style: "unit",
    unit: UNITS[power],
    maximumFractionDigits: 1,
  })
  return format.format(bytes / 1000 ** power)
}

export function countOf(count: number, one: string, many: string): string {
  return `${count.toLocaleString()} ${count === 1 ? one : many}`
}

export const countRecords = (count: number) => countOf(count, "note or item", "notes and items")
export const countPhotos = (count: number) => countOf(count, "photo", "photos")

export function describeContents({ records, photos }: { records: number; photos: number }): string {
  return photos > 0 ? `${countRecords(records)}, ${countPhotos(photos)}` : countRecords(records)
}
