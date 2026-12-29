The two patches use synthetic input matching `cases/deltas.rs`. They let the
client tests exercise the real decoders without compiling the patch generator.
To reproduce, use the Anvix CLI from the revision in the crate manifest.
Run in an empty directory, as Anvix requires a new output path.

```sh
LC_ALL=C awk 'BEGIN { for (i = 0; i < 1000; i++) printf "record:%04d\n", i }' > old
sed 's/record:0042/record:changed/' old > new
for algorithm in bsdiff zstd; do
    anvix delta old new --algorithm "$algorithm" --output "$algorithm.avdelta"
done
```
