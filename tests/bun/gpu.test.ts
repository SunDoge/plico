import { compiledTests } from "./compiled";
import { gpuCases, gpuMediaCases, gpuMediaFeatures } from "./gpu-cases";

compiledTests(gpuCases);
if (process.platform === "linux") {
  compiledTests(gpuMediaCases, { features: gpuMediaFeatures });
}
