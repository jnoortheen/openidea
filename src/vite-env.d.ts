/// <reference types="vite/client" />

declare module "virtual:mdx-guest-bundle" {
  const bundleCode: string;
  export default bundleCode;
}

declare module "virtual:icon-svgs" {
  const iconSvgs: Record<string, string>;
  export default iconSvgs;
}
