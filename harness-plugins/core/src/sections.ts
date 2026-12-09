/**
 * The one heading read: a section of the composed law layer or a block of an
 * overlay begins at a line at the first column that starts with the at sign,
 * and runs to the line before the next such line. Nothing inside a section or a
 * block is read: no page furniture is stripped and no line is picked.
 */

export interface HeadingBlock {
  heading: string
  text: string
}

export function headingBlocks(text: string): HeadingBlock[] {
  const lines = text.split("\n")
  const blocks: HeadingBlock[] = []
  let start = -1
  for (let index = 0; index < lines.length; index++) {
    if (!lines[index].startsWith("@")) continue
    if (start >= 0) blocks.push({ heading: lines[start], text: lines.slice(start, index).join("\n") })
    start = index
  }
  if (start >= 0) blocks.push({ heading: lines[start], text: lines.slice(start).join("\n") })
  return blocks
}

/** The section whose heading line is exactly the heading, or null when the layer lacks it. */
export function sectionOf(text: string, heading: string): string | null {
  return headingBlocks(text).find((block) => block.heading === heading)?.text ?? null
}

/** Every block of an overlay whose heading names one of the headings, in the overlay's order. */
export function blocksAddressedTo(text: string, headings: readonly string[]): string[] {
  return headingBlocks(text)
    .filter((block) => block.heading.split(/\s+/).some((word) => headings.includes(word)))
    .map((block) => block.text)
}
