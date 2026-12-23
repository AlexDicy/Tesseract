/** In millimetres. */
export interface Paper {
  name: string
  page: "a4" | "letter" | "plain"
  columns: number
  rows: number
  width: number
  height: number
  /** Between two columns. Rows touch each other. */
  gap: number
}

/** The labels are in the middle of the page on all of these, which gives the margins. */
export const PAPERS = {
  plain: paper("Plain paper, to cut out", "plain", [3, 7], [60, 36]),
  "a4-65": paper("A4, 65 labels of 38.1 × 21.2 mm", "a4", [5, 13], [38.1, 21.2], 2.5),
  "a4-24": paper("A4, 24 labels of 70 × 37 mm", "a4", [3, 8], [70, 37]),
  "a4-21": paper("A4, 21 labels of 63.5 × 38.1 mm", "a4", [3, 7], [63.5, 38.1], 2.54),
  "a4-8": paper("A4, 8 labels of 99.1 × 67.7 mm", "a4", [2, 4], [99.1, 67.7], 2.5),
  "letter-30": paper("Letter, 30 labels of 2⅝ × 1 in", "letter", [3, 10], [66.675, 25.4], 3.175),
  "letter-10": paper("Letter, 10 labels of 4 × 2 in", "letter", [2, 5], [101.6, 50.8], 4.76),
}

export type PaperId = keyof typeof PAPERS

function paper(
  name: string,
  page: Paper["page"],
  [columns, rows]: [number, number],
  [width, height]: [number, number],
  gap = 0,
): Paper {
  return { name, page, columns, rows, width, height, gap }
}

/** Splits the labels into sheets. The first `used` labels of the first sheet stay empty. */
export function sheetsOf<Label>(labels: Label[], { columns, rows }: Paper, used: number) {
  const all = [...Array<undefined>(used).fill(undefined), ...labels]
  const size = columns * rows
  return Array.from({ length: Math.ceil(all.length / size) }, (_, sheet) =>
    all.slice(sheet * size, (sheet + 1) * size),
  )
}
