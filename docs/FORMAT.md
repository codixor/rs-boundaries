# CBX2 format

A file starts with ASCII CBX2, a little-endian u32 decoded byte length and a little-endian CRC32 of the decoded bytes. The remainder is one raw LZ4 block. Verify a trusted SHA-256 before installation. CRC detects incidental corruption and provides no publisher authentication.

Unsigned fields below use canonical base-128 little-endian varints unless specified. All referenced indexes start at zero.

1. Read the coordinate stream byte length, then that many bytes. These are consecutive little-endian u16 values consumed during vertex decoding.
2. Read grid width and dictionary count. Height is half the width. Each strictly increasing ID is a byte length followed by ASCII letters, digits or hyphens.
3. Read runs in row-major order from the northwest. Each has a nonzero repeat count and a candidate count. Runs must fill the raster exactly. Candidates are ordered by ascending source area. Equal areas preserve partial candidates before full candidates, then original order.
4. Each candidate is twice its dictionary index plus a partial flag. Full candidates need no geometry. Partial candidates have two groups, outer then inner. Each group has a ring count. Each ring has a vertex count and that many tags. Closure is implicit.
5. Reset the vertex dictionary at each encoded cell. Tags 0 through 8 append a new vertex. The x code is tag modulo 3 and the y code is tag divided by 3. Code 0 consumes the next coordinate, code 1 means zero, and code 2 means 65535. Larger tags reuse vertex index tag minus 9. Both streams must be exhausted.

At open, long rings use latitude bands. Nonzero winding contributes +1 per outer ring and −1 per inner ring. A positive total includes the candidate. Longitude wraps at 180°. Exact horizontal grid edges belong to the northern cell, with poles clamped to the grid. A grid cell can hold several disconnected fragments with the same ID.

## Limits

The builder reads up to 16 MiB of big-endian v2 raster data. Supported widths are 60, 180 and 360. Input IDs must be declared with finite nonnegative areas. The reader limits the decoded payload to 2 MiB and file size to 2 MiB plus 10 percent. It accepts up to 4,096 IDs of 1–32 bytes, 128 candidates per cell, 255 rings per group and 3–65,536 vertices per ring. The expanded index caps stored candidates and rings at 100,000 each and band edge entries at 1,000,000. These limits bound work and memory. Validation checks structure and references. It does not certify geographic accuracy, polygon topology or the publisher.


Counts over the documented capacity return `Error::TooLarge`. Broken references, noncanonical varints, impossible runs, missing bytes and invalid shapes return `Error::InvalidData`. Format, LZ4, checksum and I/O failures have separate variants.

The reader's default longitude tie window is 2⁻⁴² degrees. It assigns grid seams to the eastern cell, including wrapping +180° to −180°, and applies the same tolerance at local integer longitude ties. Both local coordinates retain 24 fractional bits through the winding test. Vertex storage remains 16-bit. Source mode truncates both coordinates as before. Box queries retain the original directed span even when both endpoints snap to one column. For the [three recognized files](../DATA-NOTICE.md) five corridors connect finer geometry to the raster at grid-specific crossings. Each window lies in a mixed cell with both candidates already present. The refinement changes point membership only, preserving conservative box semantics. Repeated fragments contribute the replacement at most once. The source compatibility mode disables both adjustments.
