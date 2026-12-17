#!/usr/bin/env python3
"""Before merge, check the jobs GitLab actually ran, independently of the source branch's YAML."""
import unittest

from check_ci_merge import MergeChecks, PipelineJobs


class PipelineTest(unittest.TestCase):
    def setUp(self):
        self.pipeline = PipelineJobs(1, 12, "a" * 40, 34)
        self.jobs = [
            {"name": name, "status": "success", "allow_failure": False,
             "pipeline": {"id": 34, "project_id": 1, "sha": "a" * 40, "status": "success",
                          "source": "merge_request_event", "ref": "refs/merge-requests/12/head"}}
            for name in MergeChecks.STEPS
        ]

    def test_only_rerecord_can_be_optional(self):
        self.assertFalse(list(self.pipeline.problems(self.jobs + [{"name": "rust-scout-rerecord", "status": "manual",
                                                                  "allow_failure": True}])))
        for job in self.jobs:
            with self.subTest(name=job["name"]):
                self.assertTrue(list(self.pipeline.problems([other for other in self.jobs if other != job])))
                for change in ({"status": "skipped"}, {"allow_failure": True}, {"status": "failed"}, {"status": "manual"}):
                    self.assertTrue(list(self.pipeline.problems([other if other != job else job | change for other in self.jobs])))

    def test_same_successful_mr_pipeline(self):
        for key, value in (("sha", "b" * 40), ("source", "push"), ("ref", "main"), ("status", "skipped"),
                           ("project_id", 2), ("id", 35)):
            with self.subTest(field=key):
                job = self.jobs[0]
                changed = job | {"pipeline": job["pipeline"] | {key: value}}
                self.assertTrue(list(self.pipeline.problems([changed, *self.jobs[1:]])))
        self.assertTrue(list(self.pipeline.problems([])))
        self.assertTrue(list(self.pipeline.problems([*self.jobs, self.jobs[0]])))


if __name__ == "__main__":
    unittest.main()
