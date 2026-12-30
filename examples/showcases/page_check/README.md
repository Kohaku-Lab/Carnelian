# Page check

Did the new menu reach the shop? Give each page a name, the team responsible for it and a phrase to look for.
Save this as `pages.csv`, using URLs from your own site:

```csv
team,name,url,expected
shop,Home,http://127.0.0.1:8000/home,"Tea, coffee"
docs,Help,http://127.0.0.1:8000/help,Contact us
shop,Menu,http://127.0.0.1:8000/menu,Milk
```

From this folder, run:

```sh
carnelian run main.crn pages.csv report.json
```

[The program](main.crn) reads the rows as `Page` objects. It waits for each request before starting the next,
looking for the exact text in the response body, not the rendered page. A failed request does not skip later pages.

For example, if Help returns HTTP 503 and Menu is missing `Milk`, the report is:

```json
{
  "shop": [
    {"name": "Home", "status": "ok"},
    {"name": "Menu", "status": "missing text"}
  ],
  "docs": [{"name": "Help", "status": "request failed"}]
}
```

The command replaces the report after checking all pages. It exits with a nonzero status if any check fails,
so a release script can keep the report and stop the deployment.
