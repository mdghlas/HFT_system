// SOURCE: https://unpkg.com/@pump-fun/pump-swap-sdk@1.20.0/src/sdk/offlinePumpAmm.ts (fetched 2026-09-17 by the SPEC author, round 2); EXCERPT: lines 60-70, 425-510, 895-1082, 1375-1440 of the 1,577-line file
// ---- lines 60-70
import BN from "bn.js";

export const POOL_ACCOUNT_NEW_SIZE = 300;

/**
 * Serialized sizes of the current `Pool` and `GlobalConfig` layouts, discriminator included
 * (`Pool::SIZE`, `GlobalConfig::SIZE`). Older accounts are shorter (a pool is 211 / 243 / 244 /
 * 245 / 261 bytes, a GlobalConfig 907 / 940) and lack the trailing fields, which the program's
 * versioned readers return as 0 / false; `decodePool` and `decodeGlobalConfig` zero-pad to these
 * sizes so such accounts decode the same way. A pool grown by `extend_account` is
 * `POOL_ACCOUNT_NEW_SIZE`+ bytes and decodes unchanged.
// ---- lines 425-510
  private ensureAtaInstructions(
    payer: PublicKey,
    owner: PublicKey,
    mint: PublicKey,
    ata: PublicKey,
    ataExists: boolean,
    tokenProgram: PublicKey,
  ): TransactionInstruction[] {
    return ataExists
      ? []
      : [
          createAssociatedTokenAccountIdempotentInstruction(
            payer,
            ata,
            owner,
            mint,
            tokenProgram,
          ),
        ];
  }

  /**
   * Runs `block` with the wSOL handling a legacy-WSOL leg needs: the user's wSOL ATA is created
   * when missing, funded with `amount` lamports and closed again afterwards to unwrap. For any
   * other mint `block` runs alone; that ATA holds the user's own tokens and is left as is.
   */
  private async withWsolAccount(
    payer: PublicKey,
    user: PublicKey,
    mint: PublicKey,
    ata: PublicKey,
    ataExists: boolean,
    amount: BN,
    block: () => Promise<TransactionInstruction[]>,
  ): Promise<TransactionInstruction[]> {
    const instructions: TransactionInstruction[] = [];

    if (mint.equals(NATIVE_MINT)) {
      instructions.push(
        ...this.ensureAtaInstructions(
          payer,
          user,
          NATIVE_MINT,
          ata,
          ataExists,
          TOKEN_PROGRAM_ID,
        ),
      );

      if (amount.gtn(0)) {
        instructions.push(
          SystemProgram.transfer({
            fromPubkey: user,
            toPubkey: ata,
            lamports: BigInt(amount.toString()),
          }),
          createSyncNativeInstruction(ata),
        );
      }
    }

    const blockInstructions = await block();
    instructions.push(...blockInstructions);

    if (mint.equals(NATIVE_MINT)) {
      instructions.push(
        createCloseAccountInstruction(
          ata,
          user,
          user,
          undefined,
          TOKEN_PROGRAM_ID,
        ),
      );
    }

    return instructions;
  }

  private accountExists(
    accountInfo: AccountInfo<Buffer> | null,
    owner: PublicKey,
  ): boolean {
    return accountInfo !== null && accountInfo.owner.equals(owner);
  }

// ---- lines 895-1082
    });

    return this.buyInstructions(swapSolanaState, base, maxQuote);
  }

  async sellInstructions(
    swapSolanaState: SwapSolanaState,
    baseAmountIn: BN,
    minQuoteAmountOut: BN,
  ): Promise<TransactionInstruction[]> {
    return await this.withFixPoolInstructions(swapSolanaState, async () => {
      return await this.sellInstructionsNoPool(
        swapSolanaState,
        baseAmountIn,
        minQuoteAmountOut,
      );
    });
  }

  private async withFixPoolInstructions(
    commonSolanaState: CommonSolanaState,
    block: () => Promise<TransactionInstruction[]>,
  ): Promise<TransactionInstruction[]> {
    const { poolAccountInfo, poolKey, user } = commonSolanaState;

    const instructions: TransactionInstruction[] = [];

    if (
      poolAccountInfo === null ||
      poolAccountInfo.data.length < POOL_ACCOUNT_NEW_SIZE
    ) {
      instructions.push(
        await this.offlineProgram.methods
          .extendAccount()
          .accountsPartial({
            account: poolKey,
            user,
          })
          .instruction(),
      );
    }

    return [...instructions, ...(await block())];
  }

  async sellInstructionsNoPool(
    swapSolanaState: SwapSolanaState,
    baseAmountIn: BN,
    minQuoteAmountOut: BN,
  ): Promise<TransactionInstruction[]> {
    const { userBaseAccountInfo, userQuoteAccountInfo, pool } = swapSolanaState;

    const swapAccounts = this.swapAccounts(swapSolanaState);
    const poolV2PdaKey = poolV2Pda(pool.baseMint);
    const {
      user,
      baseMint,
      quoteMint,
      userBaseTokenAccount,
      userQuoteTokenAccount,
      baseTokenProgram,
      quoteTokenProgram,
      buybackFeeRecipient,
      buybackFeeRecipientTokenAccount,
    } = swapAccounts;

    return this.withWsolAccount(
      user,
      user,
      baseMint,
      userBaseTokenAccount,
      this.accountExists(userBaseAccountInfo, baseTokenProgram),
      baseAmountIn,
      async () => {
        const instructions = [];

        if (!this.accountExists(userQuoteAccountInfo, quoteTokenProgram)) {
          instructions.push(
            createAssociatedTokenAccountIdempotentInstruction(
              user,
              userQuoteTokenAccount,
              user,
              quoteMint,
              quoteTokenProgram,
            ),
          );
        }
        const remainingAccounts = [];
        if (pool.isCashbackCoin) {
          remainingAccounts.push(
            {
              pubkey: getAssociatedTokenAddressSync(
                quoteMint,
                userVolumeAccumulatorPda(user),
                true,
                quoteTokenProgram,
              ),
              isWritable: true,
              isSigner: false,
            },
            {
              pubkey: userVolumeAccumulatorPda(user),
              isWritable: true,
              isSigner: false,
            },
          );
        }
        if (!pool.coinCreator.equals(PublicKey.default)) {
          remainingAccounts.push({
            pubkey: poolV2PdaKey,
            isWritable: false,
            isSigner: false,
          });
        }

        remainingAccounts.push(
          {
            pubkey: buybackFeeRecipient,
            isWritable: false,
            isSigner: false,
          },
          {
            pubkey: buybackFeeRecipientTokenAccount,
            isWritable: true,
            isSigner: false,
          },
        );

        instructions.push(
          await this.offlineProgram.methods
            .sell(baseAmountIn, minQuoteAmountOut)
            .accounts(swapAccounts)
            .remainingAccounts([...remainingAccounts])
            .instruction(),
        );
        if (quoteMint.equals(NATIVE_MINT)) {
          instructions.push(
            createCloseAccountInstruction(
              userQuoteTokenAccount,
              user,
              user,
              undefined,
              TOKEN_PROGRAM_ID,
            ),
          );
        }

        return instructions;
      },
    );
  }

  async sellBaseInput(
    swapSolanaState: SwapSolanaState,
    base: BN,
    slippage: number,
  ): Promise<TransactionInstruction[]> {
    const {
      baseMint,
      baseMintAccount,
      feeConfig,
      globalConfig,
      pool,
      poolBaseAmount,
      poolQuoteAmount,
    } = swapSolanaState;
    const { coinCreator, creator } = pool;

    const { minQuote } = sellBaseInput({
      base,
      slippage,
      baseReserve: poolBaseAmount,
      quoteReserve: poolQuoteAmount,
      virtualQuoteReserves: pool.virtualQuoteReserves,
      baseMintAccount,
      baseMint,
      coinCreator,
      creator,
      feeConfig,
      globalConfig,
      quoteMint: pool.quoteMint,
      isMayhemMode: pool.isMayhemMode,
      creatorFeeBps: pool.creatorFeeBps,
    });

    return this.sellInstructions(swapSolanaState, base, minQuote);
  }

// ---- lines 1375-1440
  private swapAccounts(swapSolanaState: SwapSolanaState): SwapAccounts {
    const {
      globalConfig,
      poolKey,
      pool,
      baseTokenProgram,
      quoteTokenProgram,
      user,
      userBaseTokenAccount,
      userQuoteTokenAccount,
    } = swapSolanaState;

    const protocolFeeRecipient = getFeeRecipient(
      globalConfig,
      pool.isMayhemMode,
    );

    const buybackFeeRecipient = getBuybackFeeRecipient(globalConfig);

    const {
      baseMint,
      quoteMint,
      poolBaseTokenAccount,
      poolQuoteTokenAccount,
      coinCreator,
    } = pool;

    const coinCreatorVaultAuthority = coinCreatorVaultAuthorityPda(coinCreator);

    return {
      pool: poolKey,
      globalConfig: GLOBAL_CONFIG_PDA,
      user,
      baseMint,
      quoteMint,
      userBaseTokenAccount,
      userQuoteTokenAccount,
      poolBaseTokenAccount,
      poolQuoteTokenAccount,
      protocolFeeRecipient,
      protocolFeeRecipientTokenAccount: getAssociatedTokenAddressSync(
        quoteMint,
        protocolFeeRecipient,
        true,
        quoteTokenProgram,
      ),
      buybackFeeRecipient,
      buybackFeeRecipientTokenAccount: getAssociatedTokenAddressSync(
        quoteMint,
        buybackFeeRecipient,
        true,
        quoteTokenProgram,
      ),
      baseTokenProgram,
      quoteTokenProgram,
      systemProgram: SystemProgram.programId,
      associatedTokenProgram: ASSOCIATED_TOKEN_PROGRAM_ID,
      eventAuthority: PUMP_AMM_EVENT_AUTHORITY_PDA,
      program: PUMP_AMM_PROGRAM_ID,
      coinCreatorVaultAta: coinCreatorVaultAtaPda(
        coinCreatorVaultAuthority,
        quoteMint,
        quoteTokenProgram,
      ),
      coinCreatorVaultAuthority,
    };
