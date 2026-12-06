import { buildGpuTests } from "./compiled";
import { gpuCases, gpuFeatures } from "./gpu-cases";

await buildGpuTests(gpuCases, gpuFeatures);
