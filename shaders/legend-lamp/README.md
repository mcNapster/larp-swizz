# Lamp-form shadow-atlas replacements (from fixafail/Legend v0.3.3, GPL-3.0-or-later)

Sources of the seven ray-traced local shadow replacements (`96ccb14ef981fd85`, `0e64f14fae060d04`,
`002e93a6cc2aa355`, `07c93bfb77fecebb`, `dbdbf36298727135`, `b1eb5db361c10621`, `c07823591d4c66c0`)
as Legend ships them (commit 29b7cee, `shaders/replace/`), with their includes. Not built by
`apps/larp/build.rs` (which reads `shaders/replace/`): compiled by hand into the package's
`bin\shader-replace\` in the lamp form, to pair with the writers' rules in `emit/by_hash/code.rs`:

    dxc -nologo -T cs_6_6 -E main -HV 2021 -enable-16bit-types -O3 -Qstrip_reflect -Qstrip_debug \
        -DLARP_SHADOW_ATLAS_LAYOUT=1 -DLARP_LAMP_SHADOW_FIX=1 <hash>.compute.hlsl -Fo <hash>.compute.dxil

(Windows SDK 10.0.26100 dxc, default view heap of 1,000,000 slots as the package's files.)
The atlas byte is `round(63 v) << 2 | min(class, 3)`; the trace programs count a reservation on one
ballot (larpcity/larp #3958); the denoisers store the mean of nine samples. Credits: larpcity/larp
PR #3096 (eipastel) and #3958, zeldapkmn/larp-RT 60d5d4a16, RicerBoy/DropItLikeItsHot 3cce948, Legend.
The package's earlier files are the console form (`min(class,3) << 6 | round(63 sqrt v)`).
