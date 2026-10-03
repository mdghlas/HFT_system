> ## Documentation Index
> Fetch the complete documentation index at: https://www.helius.dev/docs/llms.txt
> Use this file to discover all available pages before exploring further.

# getPreConfCoverage

> Get Preconfirmations coverage as a percentage of network stake and its distribution by region.

Use this method to get [Preconfirmations coverage](/docs/pre-confirmations/overview#coverage). The response includes network stake coverage and a regional breakdown.

## Endpoint

Send an HTTP POST request to the Helius [Gatekeeper](/docs/gatekeeper/overview) endpoint:

```text theme={"system"}
POST https://beta.helius-rpc.com/?api-key=YOUR_API_KEY
```

## Authorizations

<ParamField query="api-key" type="string" required>
  Your Helius API key, passed as the `api-key` query parameter.
</ParamField>

## Body

This method takes no parameters. Omit `params` from the request.

## Response

<ResponseField name="result.networkSharePercent" type="number">
  Percentage of total network stake covered by Helius and BAM.
</ResponseField>

<ResponseField name="result.coverageByRegion" type="object">
  Share of covered stake in each region. For example, `"fra": 0.27` means Frankfurt accounts for 27% of the covered stake.
</ResponseField>

<Note>
  Coverage is measured by stake, not by the percentage of transactions delivered.
  It covers both sources regardless of your subscription filters and does not
  guarantee a continuous stream. See [Coverage](/docs/pre-confirmations/overview#coverage).
</Note>

<RequestExample>
  ```bash cURL theme={"system"}
  curl "https://beta.helius-rpc.com/?api-key=YOUR_API_KEY" \
    -X POST \
    -H "Content-Type: application/json" \
    -d '{
      "jsonrpc": "2.0",
      "id": 1,
      "method": "getPreConfCoverage"
    }'
  ```
</RequestExample>

<ResponseExample>
  ```json Response theme={"system"}
  {
    "jsonrpc": "2.0",
    "id": 1,
    "result": {
      "networkSharePercent": 45.84,
      "coverageByRegion": {
        "ams": 0.21,
        "dub": 0.02,
        "ewr": 0.12,
        "fra": 0.27,
        "hkg": 0.01,
        "iad": 0.01,
        "lax": 0.02,
        "lon": 0.06,
        "pit": 0.01,
        "sea": 0.03,
        "sgp": 0.08,
        "slc": 0.01,
        "sqq": 0.09,
        "tyo": 0.06
      }
    }
  }
  ```
</ResponseExample>


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.