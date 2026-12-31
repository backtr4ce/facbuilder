## Material discovery and classification

Replace the existing hardcoded material selection with a discovery-driven material catalogue.

The current `catalogue.py` does not perform comprehensive material discovery. It starts with a predefined `ROLES` dictionary, infers related block identifiers through string manipulation and verifies the resulting selection. This fundamentally limits the architectural diversity of the generator.

The intended pipeline is:

**Asset discovery → Geometry analysis → Material classification → Production analysis → Architectural selection**

### Asset discovery

- Discover available blocks from the installed Minecraft and mod JARs rather than starting with a manually maintained list of block identifiers.
- Analyze block states, model inheritance, multipart models, textures, tags, item representations and production recipes.
- Discover related block families using available metadata, models, tags and naming conventions together. Do not assume that appending `_stairs` or `_slab` produces a valid identifier.
- Identify blocks requiring specialized placement rules rather than categorically excluding them because they have multiple block states.
- Use the available mod source repositories when asset metadata alone is insufficient to establish placement behavior or schematic compatibility.
- Report inaccessible resources and unsupported block types explicitly.

Do not solve material discovery by merely expanding the existing hardcoded `ROLES` dictionary. Explicit exceptions are acceptable when necessary, but they must be documented and kept separate from general discovery logic.

### Geometry and material analysis

Classify discovered blocks according to their geometry, appearance, placement characteristics and potential architectural applications.

Architectural categories should include, but not be limited to:

- Structural masonry and masonry variants.
- Foundations, plinths and retaining walls.
- Pillars, pilasters and structural supports.
- Windows, glazing, frames and grilles.
- Cornices, moldings, belt courses and decorative trim.
- Roofing, roof ridges, flashing and gutters.
- Industrial cladding, metalwork and timber.
- Chimney construction and detailing.
- Flooring and interior partitions.

Allow blocks to belong to multiple architectural categories.

Correct the current texture analysis, which repeatedly overwrites its sample and ultimately classifies a block using the last encountered texture.

Analyze representative visible model surfaces, resolving texture references and inheritance correctly. Account for transparency, surface orientation, texture variation and relevant model geometry.

Retain OKLab or another appropriate perceptual color representation, but extend the analysis beyond average color. Identify compatible material families, tonal variations, dominant colors and useful architectural contrasts.

Produce categorized visual contact sheets that make the discovered materials and their classifications inspectable.

### Production analysis

A block having a crafting recipe does not establish that it is suitable for bulk construction.

Expand recipe analysis beyond vanilla shaped crafting, shapeless crafting and stonecutting. Support relevant Create production processes and other installed recipe types where their semantics can be interpreted reliably.

Analyze production chains, ingredient quantities, output quantities, alternative recipes and ingredient tags. Handle recursive dependencies and recipe cycles correctly.

Distinguish between:

- Economically obtainable bulk construction materials.
- Materials suitable for limited architectural detailing.
- Expensive, rare or impractical materials.
- Materials whose production requirements cannot be established reliably.

Do not use expensive materials such as netherite for ordinary structural elements merely because they have valid recipes.

Represent uncertain production estimates explicitly. Do not invent costs or assume that every discovered recipe is available in the active game configuration.

### Catalogue architecture

Separate asset discovery, model resolution, texture analysis, geometry classification, recipe analysis and catalogue generation into clearly defined components.

Use descriptive, typed representations for catalogue entries and intermediate analysis results.

The generated catalogue should provide sufficient semantic information for the architectural generator to select appropriate materials without maintaining its own extensive lists of block identifiers.

Keep catalogue generation deterministic and reproducible. Avoid introducing runtime AI dependencies or requiring manual configuration for every discovered block.

Complete and verify the improved catalogue before implementing architectural features that depend on it.

## Architectural improvements

Improve the architectural quality of the existing generator using the supplied reference buildings as targets. Focus on deliberate architectural composition rather than increasing the quantity of randomly placed decorative elements.

### Architectural composition

Coordinate building zones, facade bays, structural elements, roof geometry, openings and decorative features as parts of a coherent architectural design.

Architectural details should emerge from the building's composition and purpose rather than being independently scattered across surfaces.

### Chimneys

Generate chimney groups as coherent architectural units with shared alignment, spacing, proportions, materials and detailing.

Relate their placement to roof ridges, facade bays, boiler houses and building zones. Multiple chimneys should generally have a recognizable spatial relationship rather than independent random positions.

Introduce detailed chimney geometry, including plinths, recessed panels, masonry bands, projecting crowns and material transitions.

Preserve roof geometry beneath chimneys and maintain correct layer ownership.

### Masonry and material variation

Introduce spatially coherent material variation, including:

- Subtle brick shading using compatible masonry variants.
- Spatially clustered material variation.
- Contrasting structural elements and recessed panels.
- Horizontal material transitions and decorative masonry courses.
- Complementary palettes between adjoining building sections.

Avoid independent random block replacement and visually incoherent combinations.

Material variation should respect architectural boundaries, structural composition and the overall building palette.

### Roofing

Expand roofing styles and material palettes using the improved material catalogue.

Support oxidized copper roofing, sawtooth roofs, monitor roofs, gabled roofs and appropriate transitions between adjoining sections.

Coordinate roof geometry with the facade composition beneath it. Introduce appropriate ridge detailing, contrasting ribs, flashing, overhangs and other architectural features where supported by available materials.

Ensure roof intersections are complete and do not introduce unintended openings.

### Windows and facade detailing

Introduce substantially more window compositions using the discovered architectural materials.

Vary window proportions, subdivisions, frames, recesses, glazing materials, surrounding masonry and arrangements.

Coordinate windows with facade bays, building zones, structural supports and roof geometry. Maintain a coherent visual rhythm across related sections while allowing meaningful differences between building profiles.

Different seeds should produce genuinely different architectural compositions, not merely different arrangements of the same few blocks.

All architectural materials must remain economically obtainable in quantities appropriate to their intended use.

## Building profiles

Introduce a declarative building profile system that makes adding new building types straightforward.

Each built-in profile should define immutable architectural characteristics that establish its identity, alongside editable generation defaults.

Distinguish between characteristics intrinsic to a building type and settings the user can customize.

Profile configurations should be capable of describing:

- Architectural proportions and composition.
- Preferred roof styles.
- Facade organization and window characteristics.
- Material preferences and restrictions.
- Structural characteristics.
- Chimney arrangements and other building-specific features.
- Default generation settings.

Built-in profile configurations should be owned by the frontend and passed explicitly to the backend. The backend should define, validate and consume the configuration schema rather than contain hardcoded knowledge of individual building types.

Adding a new profile, such as a railway station, service building, electrical exchange or warehouse, should primarily involve defining its configuration rather than modifying the generator's implementation.

Keep configurations declarative, serializable and compatible with headless generation, project imports and the MCP interface.

Persist sufficient profile configuration and version information with saved projects to preserve their architectural behavior when built-in profiles change.

Avoid replacing hardcoded building types with an unnecessarily complicated general-purpose scripting language.

## Code quality and maintainability

Perform a targeted cleanup of the existing codebase, including the material analysis pipeline.

Prioritize readability, explicit semantics and maintainability for both human developers and automated coding tools encountering the code for the first time.

- Extract substantial nested logic from struct initializers and other expressions into appropriately named functions or intermediate variables.
- Separate inline or deeply nested type definitions where doing so improves readability and establishes clearer responsibilities.
- Replace opaque positional tuples, parallel arrays, magic numbers and order-dependent configuration with descriptive, typed representations.
- Use named constants and descriptive identifiers where values or operations have domain-specific meaning.
- Separate responsibilities that have accumulated within individual functions, types or modules.
- Review duplicated logic and consolidate it where the underlying semantics are genuinely shared.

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

Review the widespread use of `String` as an error type. Introduce meaningful domain-specific error types using `thiserror`, preserving underlying error sources and contextual information where appropriate.

Convert errors into user-facing messages at application boundaries rather than throughout the implementation.

Apply equivalent maintainability standards to Python and frontend code.

Avoid unnecessary abstractions, excessive fragmentation, speculative optimization and wholesale rewrites. The objective is clearer code, not simply more files or types.

## Generation validation

Inspect the existing Git stash. It contains unfinished work intended to identify configurations that cannot possibly produce the expected architectural result.

Review, complete and integrate this work. Do not blindly apply or discard the stashed changes.

Introduce a pre-generation validation stage that identifies contradictory or impossible constraints before expensive generation begins.

Distinguish between:

- Genuinely impossible configurations.
- Recoverable placement conflicts.
- Nonfatal architectural warnings.

Validate available space, required architectural features, exclusions, clearance requirements, connection placement and relevant profile constraints.

Do not reject a configuration merely because the current placement heuristic cannot immediately find a solution. Distinguish proven constraint violations from generation failures.

When a configuration is rejected, explain the conflicting constraints and preserve the last valid design.

Do not silently remove required geometry, violate footprint guarantees or weaken constraints to make generation succeed.

Retain post-generation validation for conditions that cannot reliably be established beforehand.

## Alternative generation and seeds

Investigate the current behavior of the Next button when no subsequent alternative exists.

Generating a new alternative should deterministically derive new seeds from the current alternative's seeds.

Preserve locked layers and their placements while advancing the seeds of unlocked layers independently.

The same initial configuration and seeds must produce the same sequence of alternatives. Avoid short seed cycles, accidental correlations between layers and dependence on global randomness.

Navigating existing alternatives must restore their exact configurations and seeds without generating a different result.

Verify that saving, reopening and transferring a project through design codes preserves the alternative sequence and its seed progression.

## Verification and development workflow

Preserve existing functionality, footprint guarantees, independent layer regeneration, project serialization, MCP compatibility and manual editing capabilities.

Maintain compatibility with existing projects where practical. Introduce explicit migrations when configuration or serialization changes require them.

Add meaningful regression tests covering:

- Material discovery and classification.
- Model inheritance and texture resolution.
- Recipe analysis and production restrictions.
- Building profile configuration and serialization.
- Geometry ownership and roof intersections.
- Impossible configurations and recoverable conflicts.
- Deterministic seed progression.
- Alternative navigation and project persistence.
- Independent layer regeneration and layer isolation.
- Schematic export compatibility.

Inspect representative generated buildings visually, including different profiles, irregular footprints, roof compositions, window styles and chimney arrangements.

Do not consider architectural improvements complete merely because generation succeeds or automated tests pass. Inspect the resulting buildings against the supplied architectural references.

Follow the established commit conventions and commit coherent milestones incrementally. Reuse established domain names for related changes.

Explicitly identify bug fixes as bug fixes rather than describing every correction as a new feature.

Produce readable, idiomatic and properly formatted source code from the beginning. Run the relevant formatting, linting, compilation and testing checks before committing.

Implement these improvements in dependency order, beginning with material discovery and classification. Verify each milestone before building subsequent functionality on top of it.

Do not introduce unrelated features or redesign the application. Complete and verify these improvements before expanding the scope.
