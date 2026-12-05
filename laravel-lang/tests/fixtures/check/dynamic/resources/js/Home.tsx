export const a = (name: string, kind: string) => [t('Hello ' + name), t("shop." + kind), choice('shop.' + kind, 2)];
