## Architectural improvements

Improve the architectural quality of the existing generator using the supplied reference buildings as targets. Focus on deliberate architectural composition rather than increasing the quantity of randomly placed decorative elements.

- Generate chimney groups as coherent architectural units with shared alignment, spacing, proportions and detailing. Relate their placement to roof ridges, facade bays and building zones. Introduce detailed chimney geometry, including plinths, recessed panels, masonry bands and projecting crowns.
- Introduce spatially coherent material variation, including brick shading, clustered masonry variants, contrasting structural elements, horizontal material transitions and complementary palettes between building sections. Avoid independent random block replacement.
- Expand roofing styles and material palettes, including oxidized copper, sawtooth roofs, monitor roofs and appropriate transitions between adjoining sections. Coordinate roof geometry with the facade composition beneath it.
- Perform a deeper analysis of the installed decorative blocks, their models, block states, textures and recipes. Categorize them according to architectural purpose rather than relying primarily on block names. Pay particular attention to windows, window frames, moldings, cornices, pillars, roofing, structural elements and masonry variants.
- Introduce substantially more window compositions, including different proportions, subdivisions, frames, recesses and arrangements. Windows should vary coherently between building profiles, zones and seeds.

All architectural materials must remain economically obtainable in bulk.

## Building profiles

Introduce a declarative building profile system that makes adding new building types straightforward.

Each built-in profile should define immutable architectural characteristics that establish its identity, alongside editable generation defaults. Distinguish between characteristics intrinsic to a building type and settings the user can customize.

Built-in profile configurations should be owned by the frontend and passed explicitly to the backend. The backend should define, validate and consume the configuration schema rather than contain hardcoded knowledge of individual building types.

Adding a new profile, such as a railway station, service building, electrical exchange or warehouse, should primarily involve defining its configuration rather than modifying the generator's implementation.

Keep the configuration declarative, serializable and compatible with headless generation, project imports and the MCP interface.

## Code quality and maintainability

Perform a targeted cleanup of the existing codebase. Prioritize readability, explicit semantics and maintainability for both human developers and automated coding tools encountering the code for the first time.

- Extract substantial nested logic from struct initializers and other expressions into appropriately named functions or intermediate variables.
- Separate inline or deeply nested type definitions where doing so improves readability and establishes clearer responsibilities.
- Replace opaque positional tuples, parallel arrays, magic numbers and order-dependent configuration with descriptive, typed representations.

For example, the following configuration is unnecessarily difficult to understand:

```rust
let defaults = [
    (true, 0),
    (true, 2),
    (true, 100),
    (true, 1),
    (false, 4),
    (false, 5),
    (false, 3),
    (true, 10),
];
```

The meaning of each entry should be apparent without locating another array, inspecting iteration order or tracing its consumers. Use named fields and explicit associations with the corresponding layers.

Review constant expressions and use appropriate language features where they communicate intent more clearly. For example:

```rust
const MAX_TRANSFER_BYTES: usize = 16 << 20;
```

Review the widespread use of `String` as an error type. Introduce meaningful domain-specific error types using `thiserror`, preserving underlying error sources and contextual information where appropriate. Convert errors into user-facing messages at application boundaries rather than throughout the implementation.

Avoid unnecessary abstractions, excessive fragmentation and wholesale rewrites. The objective is clearer code, not simply more files or types.

## Generation validation

Inspect the existing Git stash. It contains unfinished work intended to identify configurations that cannot possibly produce the expected architectural result.

Review, complete and integrate this work. Do not blindly apply or discard the stashed changes.

Introduce a pre-generation validation stage that identifies contradictory or impossible constraints before expensive generation begins. Distinguish between genuinely impossible designs, recoverable conflicts and nonfatal architectural warnings.

When a configuration is rejected, explain the conflicting constraints and preserve the last valid design. Do not silently remove required geometry, violate footprint guarantees or weaken constraints to make generation succeed.

## Alternative generation and seeds

Investigate the current behavior of the Next button when no subsequent alternative exists.

Generating a new alternative should deterministically derive new seeds from the current alternative's seeds. Preserve locked layers and their placements, while advancing the seeds of unlocked layers independently.

The same initial configuration and seeds must produce the same sequence of alternatives. Avoid short seed cycles, accidental correlations between layers and dependence on global randomness.

Navigating existing alternatives must restore their exact configurations and seeds without generating a different result.

## Verification and development workflow

Preserve existing functionality, footprint guarantees, independent layer regeneration, project serialization and manual editing capabilities.

Inspect representative generated buildings visually, including different profiles, irregular footprints, roof compositions, window styles and chimney arrangements. Add meaningful regression tests for geometry ownership, impossible configurations, seed progression and layer isolation.

Follow the established commit conventions and commit coherent milestones incrementally. Explicitly identify bug fixes as bug fixes rather than describing every correction as a new feature.

Produce readable, idiomatic and properly formatted source code from the beginning. Run the relevant formatting, linting, compilation and testing checks before committing.

Do not introduce unrelated features or redesign the application. Complete and verify these improvements before expanding the scope.
