# Hardware ray tracing (DXR): the plan

Status, 2026-11-27: the first, describing step works (`VICTORY_BVH_CALLS=1`, measurements below).
Nothing of the title's ray tracing runs on the host's DXR yet.

## What is known

- The title's ray tracing is D3D12 ray tracing as the console does it ("XDXR"): its shaders use
  inline ray tracing (`RayQuery`), which the console's compiler lowers to ordinary compute code, a
  traversal loop with a stack and the node test `image_bvh*_intersect_ray`; its structures are built
  by `XboxBvhBuilder.dll`, which the title ships and calls.
- `XboxBvhBuilder.dll` is a C++ class whose methods take **D3D12's own descriptions**
  (exports, decorated):
  - `BuildRaytracingAccelerationStructure(ID3D12GraphicsCommandList4*,
    const D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC*, UINT,
    const D3D12_RAYTRACING_ACCELERATION_STRUCTURE_POSTBUILD_INFO_DESC*)`
  - `BuildRaytracingAccelerationStructureBatched2X(ID3D12GraphicsCommandList6*, UINT,
    const D3D12XBOX_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_BATCHED_DESC2*)` (console layout)
  - `CopyRaytracingAccelerationStructure(ID3D12GraphicsCommandList4*, u64, u64, COPY_MODE)`
  - `GetRaytracingAccelerationStructurePrebuildInfo(const ..._INPUTS*, const D3D12XBOX_XDXR_STREAM_DESC*,
    ..._PREBUILD_INFO*)`
  - `Rehydrate...X` (one, batched, batched 2): structures shipped pre-built and packed, unpacked in
    place; `CpuValidateResultX`, `ValidateRehydrateAccelerationStructureBuildDesc`,
    `Set64BitMortonCodes`, constructor and destructor.
- So the title tells the builder what each structure holds (vertex and index buffers by address,
  formats, counts; a top level's instance descriptions) in the very form the host's DXR takes.
- A console triangle node holds its vertices (five of three floats, up to four triangles), an
  instance node its 3x4 matrix and the bottom level's address (`crates/victory-shader/src/bvh.rs`,
  docs/fork-ray-tracing.md): the geometry of the shipped, packed structures can be read from them
  after rehydration.

## What the title builds (measured)

`VICTORY_BVH_CALLS=1`, RTX 5070 Ti, the opening with `VICTORY_RT_LITE=1`, 2026-11-27, per 5 seconds:

- **Every build goes through the batched console form** (`...Batched2X`, 36-45 calls of 380-580 items);
  the plain `BuildRaytracingAccelerationStructure` is never called. An item is 80 bytes: a
  `D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC` (48), u32 the post-build descriptions' count
  (1), u32 0, u64 their address, 16 bytes of 0.
- Top levels: 8-88 builds of 4,000-91,000 instances in all. Bottom levels: 300-570 builds of 1.2-6.6
  million triangles, and 77-266 updates (flags 0x2b: perform update).
- Geometry: triangles only; vertices `R32G32B32_FLOAT` (stride 12) or `R16G16B16A16_FLOAT` (stride
  8), 16-bit indices (formats 53 and 57); a few dozen strides carry bit 15 (0x8008, 0x800c), a
  console addition to learn. All of this the host's DXR takes as it is.
- 10-80 structures rehydrated, 3-77 compactions (copy mode 1), 150-1,900 prebuild queries.

## The path

1. **Describe** (done, `crates/victory-hle/src/modules/bvh_builder.rs`, `VICTORY_BVH_CALLS=1`): the
   title's calls go through ours, which count and describe them in the log and call the title's DLL.
   To learn: builds a frame (top, bottom, updates), geometry formats and counts, instance counts, the
   batched form's layout, how many structures are rehydrated.
2. **Host structures beside the title's**: for each build, the same build on the host's DXR from the
   same buffers (title memory by address, `memory.rs`), kept by the title's destination address;
   rehydrated structures from their triangle nodes; top levels from the instance descriptions, each
   instance pointing at the host's bottom level made for the title's address. The title's own builder
   keeps running: nothing the title reads changes. Measure the host builds' cost.
3. **Shadow rays first**: find the lowered `RayQuery` traversal in the shadow programs' native code
   (one loop shape, the console compiler's) and give such a loop a host form: `RayQuery` on the host
   top level with `ACCEPT_FIRST_HIT_AND_END_SEARCH`, its result in the loop's live-out registers
   (hit or not, the distance). Compare pictures with the emulated path.
4. **Reflections and indirect light**: the committed hit's primitive, instance and barycentrics in
   the form the title's code after the loop reads them (it reads the hit triangle node and instance
   node by pointer: a table from host hits to the title's node pointers).
5. **The title's builder off** where every program that reads a structure has a host form.

## Risks

- The lowered loop's shape can differ between programs (alpha-tested any-hit, procedural
  primitives, culling flags); each shape needs its own match, and a program that matches none keeps
  the emulated path.
- The title reads its structures by address in other ways (sizes, compaction, refits): with its
  builder running (steps 2-4) nothing changes for it; step 5 needs each such read accounted for.
- Host structures cost card memory beside the title's (16 GB on the test card).
