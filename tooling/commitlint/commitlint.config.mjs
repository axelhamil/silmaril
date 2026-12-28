export default {
  extends: ["@commitlint/config-conventional"],
  rules: {
    "subject-case": [2, "always", "lower-case"],
    // Dependabot writes long lines.
    "body-max-line-length": [0],
    "footer-max-line-length": [0],
  },
};
