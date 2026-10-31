import test from "node:test";
import assert from "node:assert/strict";
import { hasComparableLineage } from "../src/lib/assetCompare.ts";

test("asset lineage tags are comparable", () => {
  assert.equal(hasComparableLineage(["workflow", "lineage:asset-1"]), true);
  assert.equal(hasComparableLineage(["lineage-attachment:att-1"]), true);
  assert.equal(hasComparableLineage(["workflow:wf.json"]), false);
  assert.equal(hasComparableLineage(["lineage:"]), false);
});
