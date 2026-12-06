import { buildGpuTests } from "./compiled";
import { gpuCasesForHost, gpuFeaturesForHost } from "./gpu-cases";

await buildGpuTests(gpuCasesForHost, { features: gpuFeaturesForHost });
